/*
 * the aoide music player's bars, for the lock screen
 *
 * `aoide viz --bars N` prints one line whenever its bars move: N levels, a
 * `;`, then N peak caps, each 0 to 1000, and nothing while the music is
 * paused. aoide does the listening and the movement itself, so the bars here
 * move like the ones in its own window, and nothing of its socket protocol is
 * known here (that changes with its versions)
 *
 * the command only runs while the lock screen is drawn. the lock view calls
 * `watched()` on every draw; the first draw starts the command, and it's
 * stopped when lines stay undrawn (unlocked, or the screen went off) or when
 * the lock view hasn't drawn for longer than its clock would make it. without
 * aoide, or with its daemon not running, the command exits at once and there
 * are no bars
 */

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use amane::{Color, Service};

use crate::theme::Theme;

// how many bars are asked for; every monitor shows all of them across its width
pub const BARS: usize = 64;

// the top of aoide's numbers, a full bar
const FULL: f32 = 1000.0;

// lines nobody drew for this long mean no lock screen is on a lit monitor
const UNDRAWN: Duration = Duration::from_secs(2);

/*
 * the lock view draws at least once a minute, for its clock; this long
 * without a draw and the session is unlocked, with the music paused
 */
const UNLOCKED: Duration = Duration::from_secs(90);

// how often a silent command is looked at, to notice the unlock above
const CHECK: Duration = Duration::from_secs(5);

// between two starts, so a missing aoide isn't started on every key typed
const RESTART_DELAY: Duration = Duration::from_secs(5);

// how many solid blocks a full bar is cut into, each its own color
pub const SEGMENTS: usize = 12;

// see-through enough for the wallpaper to show, solid enough to read as bars
const BAR_ALPHA: u8 = 0xcc;

// when a lock view last drew; the thread sleeps on the condvar until one does
static DRAWN: Mutex<Option<Instant>> = Mutex::new(None);
static DREW: Condvar = Condvar::new();

pub struct Visualizer {
    // empty while nothing moves, so the lock screen draws no bars at all
    levels: Vec<f32>,
    peaks: Vec<f32>,
}

impl Service for Visualizer {
    fn new() -> Self {
        Self {
            levels: Vec::new(),
            peaks: Vec::new(),
        }
    }

    fn listen() {
        let mut stopped = Instant::now();

        loop {
            wait_for_draw_after(stopped);

            if let Some(child) = start_command() {
                follow(child);
            }

            store(Bars::default());

            thread::sleep(RESTART_DELAY);

            stopped = Instant::now();
        }
    }
}

// reading, safe inside views
impl Visualizer {
    // the bars from left to right, 0 to 1; empty when there's nothing to show
    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    // the cap above each bar, 0 to 1
    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }
}

/*
 * the lock view says it's drawing; only touches a static, safe in a view.
 * this is what starts the command and what keeps it running
 */
pub fn watched() {
    *DRAWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());

    DREW.notify_all();
}

fn last_draw() -> Option<Instant> {
    *DRAWN.lock().unwrap_or_else(PoisonError::into_inner)
}

// sleeps, without waking up in between, until a lock view draws after `time`
fn wait_for_draw_after(time: Instant) {
    let mut drawn = DRAWN.lock().unwrap_or_else(PoisonError::into_inner);

    while !drawn.is_some_and(|drawn| drawn > time) {
        drawn = DREW.wait(drawn).unwrap_or_else(PoisonError::into_inner);
    }
}

fn start_command() -> Option<Child> {
    Command::new("aoide")
        .arg("viz")
        .arg("--bars")
        .arg(BARS.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/*
 * stores the command's lines until it exits or nobody watches anymore. the
 * lines arrive through a channel from their own thread, so a silent command
 * (music paused) can still be looked at and stopped
 */
fn follow(mut child: Child) {
    let Some(stdout) = child.stdout.take() else {
        stop(child);

        return;
    };

    let (sender, receiver) = mpsc::channel::<Bars>();

    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else {
                break;
            };

            // a line that isn't bars is skipped, the next one may be
            let Some(bars) = parse(&line, BARS) else {
                continue;
            };

            if sender.send(bars).is_err() {
                break;
            }
        }
    });

    // the first line stored that no draw has answered yet
    let mut undrawn_since: Option<Instant> = None;

    loop {
        match receiver.recv_timeout(CHECK) {
            Ok(bars) => {
                store(bars);

                let now = Instant::now();

                match undrawn_since {
                    Some(since) if last_draw().is_some_and(|drawn| drawn > since) => {
                        undrawn_since = Some(now);
                    }
                    Some(since) if now.duration_since(since) > UNDRAWN => break,
                    Some(_) => {}
                    None => undrawn_since = Some(now),
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if last_draw().is_none_or(|drawn| drawn.elapsed() > UNLOCKED) {
                    break;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    stop(child);
}

// the command may still run when its output broke off; never leave it or a zombie behind
fn stop(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

// writes only on a change, so a lock screen at rest isn't redrawn
fn store(bars: Bars) {
    let changed = {
        let visualizer = Visualizer::read();

        visualizer.levels != bars.levels || visualizer.peaks != bars.peaks
    };

    if changed {
        let mut visualizer = Visualizer::write();

        visualizer.levels = bars.levels;
        visualizer.peaks = bars.peaks;
    }
}

#[derive(Debug, Default, PartialEq)]
struct Bars {
    levels: Vec<f32>,
    peaks: Vec<f32>,
}

/*
 * one line of `aoide viz`: `412 880 97;500 910 120` for three bars. anything
 * else gives nothing (another count, a word, a number past 1000), and so does
 * the line of zeros aoide ends with when the music stops: bars at rest are no
 * bars
 */
fn parse(line: &str, bars: usize) -> Option<Bars> {
    let (levels, peaks) = line.trim_end().split_once(';')?;

    let levels = numbers(levels, bars)?;
    let peaks = numbers(peaks, bars)?;

    if levels.iter().chain(&peaks).all(|&value| value == 0.0) {
        return Some(Bars::default());
    }

    Some(Bars { levels, peaks })
}

// exactly `count` numbers from 0 to 1000, as 0 to 1
fn numbers(text: &str, count: usize) -> Option<Vec<f32>> {
    let numbers: Vec<f32> = text
        .split(' ')
        .map(|number| {
            let number: u16 = number.parse().ok()?;

            (f32::from(number) <= FULL).then(|| f32::from(number) / FULL)
        })
        .collect::<Option<_>>()?;

    (numbers.len() == count).then_some(numbers)
}

/*
 * the color of a bar's block, 0 the lowest: green at the bottom, through the
 * warning color, to the error color at the top, like the bars in aoide's own
 * window with the theme written for it (theme.rs). each block is one solid
 * color: a real gradient would go through vello
 */
pub fn segment_color(t: &Theme, segment: usize) -> Color {
    let stops = [crate::theme::OK, t.warning, t.error];

    let last = (SEGMENTS - 1).max(1) as f32;
    let place = (segment as f32 / last).clamp(0.0, 1.0) * (stops.len() - 1) as f32;

    let from = (place.floor() as usize).min(stops.len() - 2);
    let amount = place - from as f32;

    let mix = |from: u8, to: u8| {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round() as u8
    };

    let (low, high) = (stops[from], stops[from + 1]);

    Color::rgba(
        mix(low.red(), high.red()),
        mix(low.green(), high.green()),
        mix(low.blue(), high.blue()),
        BAR_ALPHA,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::theme;

    #[test]
    fn a_line_is_levels_then_peaks() {
        let bars = parse("500 1000 0;750 1000 250\n", 3).unwrap();

        assert_eq!(bars.levels, vec![0.5, 1.0, 0.0]);
        assert_eq!(bars.peaks, vec![0.75, 1.0, 0.25]);
    }

    #[test]
    fn bars_at_rest_are_no_bars() {
        assert_eq!(parse("0 0 0;0 0 0", 3), Some(Bars::default()));
    }

    #[test]
    fn anything_else_is_skipped() {
        // another count than asked for
        assert_eq!(parse("1 2;1 2", 3), None);
        assert_eq!(parse("1 2 3;1 2", 3), None);
        assert_eq!(parse("1 2 3 4;1 2 3 4", 3), None);

        // no caps
        assert_eq!(parse("1 2 3", 3), None);

        // not numbers, or not ones aoide prints
        assert_eq!(parse("1 two 3;1 2 3", 3), None);
        assert_eq!(parse("1 -2 3;1 2 3", 3), None);
        assert_eq!(parse("1 2.5 3;1 2 3", 3), None);
        assert_eq!(parse("1 1001 3;1 2 3", 3), None);
        assert_eq!(parse("1  2 3;1 2 3", 3), None);

        assert_eq!(parse("", 3), None);
        assert_eq!(parse(";", 3), None);
        assert_eq!(parse("aoide: no daemon is running", 3), None);
    }

    #[test]
    fn blocks_go_from_green_through_warning_to_error() {
        let t = theme();

        let solid = |color: Color| (color.red(), color.green(), color.blue());

        assert_eq!(
            solid(segment_color(&t, 0)),
            solid(crate::theme::OK),
            "the lowest block"
        );

        assert_eq!(
            solid(segment_color(&t, SEGMENTS - 1)),
            solid(t.error),
            "the highest block"
        );

        // past the top stays the top color, whatever a caller asks
        assert_eq!(
            segment_color(&t, SEGMENTS + 5),
            segment_color(&t, SEGMENTS - 1)
        );

        assert_eq!(segment_color(&t, 0).alpha(), BAR_ALPHA);
    }
}
