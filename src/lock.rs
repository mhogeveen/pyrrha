/*
 * the lock screen, shown on every monitor while the session is locked: the time,
 * the date, who's logged in and a password box; the password is checked through
 * PAM's login service, the same as logging in on a tty
 *
 * while the aoide music player plays, its bars move along the bottom edge,
 * behind the rest (visualizer.rs)
 *
 * lock from the session panel, `amane ipc call lock`, `loginctl lock-session` or
 * by suspending (see session.rs)
 *
 * test it with another tty logged in: a locked session stays locked even when
 * the shell dies, `loginctl terminate-session <id>` from there gets you out
 */

use std::env;
use std::path::PathBuf;

use amane::{
    Align::{Center, End, Start},
    Column, Image, LayerWindow, Lock, Monitor, Padding, Rectangle, Row, Service,
    Size::Parent,
    Stack, Text, TextInput, Weight, Widget, children,
};

use crate::clock::Clock;
use crate::eye_breaks;
use crate::theme::{Theme, theme};
use crate::visualizer::{self, Visualizer};
use crate::wallpaper::Wallpaper;
use crate::wallpaper_copies::{self, Prepared};

// the wallpaper behind the lock screen: a small copy, blurred once, then darkened
const BLURRED: (u32, u32) = (320, 180);
const BLUR: u32 = 6;
const DARKEN: f32 = 0.6;

const INPUT: &str = "lock-password";

// the big clock, the date under it, and the room before the login part
const CLOCK_SIZE: f32 = 72.0;
const DATE_SIZE: f32 = 18.0;
const CLOCK_ROOM: f32 = 32.0;

// the user's name, the password box and the line saying how it went
const LOGIN_SIZE: f32 = 16.0;
const STATUS_SIZE: f32 = 14.0;
const BOX_WIDTH: f32 = 320.0;
const BOX_HEIGHT: f32 = 44.0;
const BOX_BORDER: f32 = 1.0;
const BOX_SIDES: f32 = 12.0;

// between the lines of the column
const GAP: f32 = 12.0;

// aoide's bars along the bottom edge: how high a full bar is, and between two bars
const BARS_HEIGHT: f32 = 240.0;
const BARS_GAP: f32 = 6.0;

// the line a bar's highest point of a moment ago stays at, and falls from
const CAP_HEIGHT: f32 = 2.0;

// thinner than this isn't drawn: a sliver of a block only flickers
const THINNEST: f32 = 0.5;

pub fn view(monitor: &Monitor) -> LayerWindow {
    /*
     * away from the screen while locked: the next eye break comes 20 minutes
     * after unlocking; only touches the cycle, safe in a view
     */
    eye_breaks::restart_cycle();

    let t = theme();
    let clock = Clock::read();
    let lock = Lock::read();

    let (status, status_color) = if lock.checking() {
        ("Checking…", t.fg_dim)
    } else if lock.failed() {
        ("Wrong password", t.accent)
    } else {
        ("", t.fg_dim)
    };

    let user = env::var("USER").unwrap_or_default();

    /*
     * every monitor shows its own box under the same name, so they hold the same
     * text and typing works on whichever monitor the compositor sends keys to
     */
    let password = Rectangle::new()
        .width(BOX_WIDTH)
        .height(BOX_HEIGHT)
        .fill(t.bg1)
        .border(BOX_BORDER, if lock.failed() { t.accent } else { t.bg3 })
        .padding(Padding {
            top: 0.0,
            right: BOX_SIDES,
            bottom: 0.0,
            left: BOX_SIDES,
        })
        .align_child(Start, Center)
        .child(
            TextInput::new(INPUT)
                .placeholder("Password")
                .password()
                .focused()
                .size(LOGIN_SIZE)
                .color(t.fg)
                .on_submit(|password| {
                    // an empty Enter would cost a PAM attempt and say "Wrong password"
                    if password.is_empty() {
                        return;
                    }

                    TextInput::set_text(INPUT, "");

                    Lock::unlock(&password);
                }),
        );

    let content = Column::new(children![
        Text::new(clock.time())
            .size(CLOCK_SIZE)
            .weight(Weight::Bold)
            .color(t.fg),
        Text::new(clock.date()).size(DATE_SIZE).color(t.fg_dim),
        // room between the clock and the login part
        Rectangle::new().width(1.0).height(CLOCK_ROOM),
        Text::new(user).size(LOGIN_SIZE).color(t.fg),
        password,
        Text::new(status).size(STATUS_SIZE).color(status_color),
    ])
    .gap(GAP)
    .align(Center);

    let mut layers = background(&t);

    if let Some(bars) = bars(&t, monitor) {
        layers.push(Box::new(bars));
    }

    layers.push(Box::new(
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .align_child(Center, Center)
            .child(content),
    ));

    // the compositor sizes lock screens to the monitor, so this size is never used
    LayerWindow::new()
        .width(1.0)
        .height(1.0)
        .child(Stack::new(layers).width(Parent).height(Parent))
}

/*
 * the wallpaper in use, blurred and darkened so the clock and password box read
 * well on any picture; plain bg_deep without one, the same as mango's root_color.
 * a lock surface can't show what's under it, so none can't be see-through here
 */
fn background(t: &Theme) -> Vec<Box<dyn Widget>> {
    let plain = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(t.bg_deep);

    let Some(picture) = Wallpaper::read().current().map(PathBuf::from) else {
        return vec![Box::new(plain)];
    };

    // shrunk from the picker's tile copy when there is one, so the first lock doesn't decode the original
    let source = match wallpaper_copies::tile(&picture) {
        Prepared::Ready(file) => file,
        Prepared::Waiting | Prepared::Unavailable => picture,
    };

    let blurred = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(blurred(source));

    let dark = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(t.bg_deep)
        .opacity(DARKEN);

    vec![Box::new(plain), Box::new(blurred), Box::new(dark)]
}

/*
 * aoide's bars across the bottom of the monitor, or nothing while no music
 * plays, so a silent lock screen is drawn as before. saying it's watched is
 * what keeps the bars coming, see visualizer.rs
 */
fn bars(t: &Theme, monitor: &Monitor) -> Option<Rectangle> {
    visualizer::watched();

    let visualizer = Visualizer::read();

    let count = visualizer.levels().len();

    if count == 0 {
        return None;
    }

    // every bar the same width, the gaps between them taken off first
    let between = BARS_GAP * (count - 1) as f32;
    let width = ((monitor.width as f32 - between) / count as f32).max(1.0);

    let bars = visualizer
        .levels()
        .iter()
        .zip(visualizer.peaks())
        .map(|(&level, &peak)| Box::new(bar(t, width, level, peak)) as Box<dyn Widget>)
        .collect();

    Some(
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .align_child(Center, End)
            .child(Row::new(bars).gap(BARS_GAP).align(End)),
    )
}

/*
 * one bar, standing on the bottom edge: solid blocks from green up to the
 * error color, the highest one cut off at the level, and the cap above them.
 * only rectangles, and see-through colors instead of opacity: gradients and
 * groups go through vello (docs/amane.md)
 */
fn bar(t: &Theme, width: f32, level: f32, peak: f32) -> Column {
    let block = BARS_HEIGHT / visualizer::SEGMENTS as f32;

    let filled = level.clamp(0.0, 1.0) * BARS_HEIGHT;
    let cap = peak.clamp(0.0, 1.0) * BARS_HEIGHT;

    // a column goes down, so the highest part comes first
    let mut parts: Vec<Box<dyn Widget>> = Vec::new();

    if cap - filled > CAP_HEIGHT {
        parts.push(Box::new(
            Rectangle::new().width(width).height(CAP_HEIGHT).fill(t.fg),
        ));

        // the room between the cap and the bar
        parts.push(Box::new(
            Rectangle::new()
                .width(width)
                .height(cap - filled - CAP_HEIGHT),
        ));
    }

    for segment in (0..visualizer::SEGMENTS).rev() {
        let height = (filled - segment as f32 * block).min(block);

        if height < THINNEST {
            continue;
        }

        parts.push(Box::new(
            Rectangle::new()
                .width(width)
                .height(height)
                .fill(visualizer::segment_color(t, segment)),
        ));
    }

    // a bar with nothing to show still takes its place in the row
    if parts.is_empty() {
        parts.push(Box::new(Rectangle::new().width(width).height(0.0)));
    }

    Column::new(parts)
}

// the lock screen's picture; warm_up must ask for exactly this, or amane decodes it again
fn blurred(source: PathBuf) -> Image {
    Image::cover(source)
        .thumbnail(BLURRED.0, BLURRED.1)
        .blurred(BLUR)
}

/*
 * an empty rectangle filled with the lock screen's picture, drawn on the
 * wallpaper's window (src/wallpaper.rs): amane starts decoding a fill when it
 * draws the rectangle, whatever its size, and keeps the blurred copy, so the
 * picture is ready when the screen locks instead of popping in after. at 0×0
 * nothing reaches the gpu. only once the tile copy is there: asking for the
 * original would decode it at full size, what the copies avoid
 */
pub fn warm_up() -> Rectangle {
    let empty = Rectangle::new().width(0.0).height(0.0);

    let Some(picture) = Wallpaper::read().current().map(PathBuf::from) else {
        return empty;
    };

    match wallpaper_copies::tile(&picture) {
        Prepared::Ready(file) => empty.fill(blurred(file)),
        Prepared::Waiting | Prepared::Unavailable => empty,
    }
}
