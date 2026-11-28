/*
 * the shell's colors, and the accent picked in the system panel
 *
 * the five accent colors themselves are in AccentColor; every view calls
 * theme(), which reads the Accent service, so picking a new accent redraws
 * every window by itself: the bar, panels, popups, lock screen
 *
 * the strata file manager follows too: its cendre theme file
 * (~/.config/strata/themes/cendre.toml) links to one kept in the state folder
 * (~/.nixos/home/strata.nix), written here at launch and on every new accent;
 * strata re-reads it when it changes
 *
 * and so does the aoide music player, the same way: aoide-theme.toml in the
 * state folder, for ~/.config/aoide/themes/cendre.toml to link to; aoide
 * watches the link's target and recolors a running player at once
 */

use std::fs;

use amane::{Color, Service};

use crate::state;

// the file in the state folder the accent is kept in
const STATE: &str = "accent";

// the file in the state folder strata's theme links to
const STRATA_THEME: &str = "strata-theme.toml";

// the file in the state folder aoide's theme links to
const AOIDE_THEME: &str = "aoide-theme.toml";

/*
 * cendre's ok green, the low end of aoide's bars, in its own window and on
 * the lock screen (visualizer.rs); not in Theme, since the shell itself shows
 * no status colors
 */
pub const OK: Color = Color::rgb(0x43, 0xb1, 0x6a);

pub struct Theme {
    // the one picked in the system panel, used for every accent in the shell
    pub accent: Color,

    // text on an accent fill; dark reads well on all five, light ones included
    pub on_accent: Color,

    /*
     * the two colors besides the accent, for bar dots that must stand out
     * whatever accent is picked: error for the privacy dot and recording
     * time, warning for the idle-off dot
     */
    pub error: Color,
    pub warning: Color,

    pub fg: Color,
    pub fg_dim: Color,
    pub comment: Color,

    // not drawn by the shell yet; the lines in aoide's theme
    pub gutter: Color,
    pub bg_deep: Color,
    pub bg0: Color,
    pub bg1: Color,
    pub bg2: Color,
    pub bg3: Color,
    pub bg4: Color,
    pub bg5: Color,
}

pub fn theme() -> Theme {
    let accent = Accent::read().color;

    Theme {
        accent: accent.color(),
        on_accent: BG_DEEP,
        error: Color::rgb(0xd2, 0x57, 0x80),
        warning: Color::rgb(0xf4, 0xa2, 0x1c),
        fg: Color::rgb(0xe6, 0xd5, 0xc2),
        fg_dim: Color::rgb(0xa0, 0x93, 0x84),
        comment: Color::rgb(0x73, 0x66, 0x5b),
        gutter: Color::rgb(0x4e, 0x46, 0x41),
        bg_deep: BG_DEEP,
        bg0: Color::rgb(0x17, 0x13, 0x11),
        bg1: Color::rgb(0x20, 0x1b, 0x19),
        bg2: Color::rgb(0x2a, 0x24, 0x22),
        bg3: Color::rgb(0x36, 0x2f, 0x2c),
        bg4: Color::rgb(0x46, 0x3e, 0x3a),
        bg5: Color::rgb(0x5a, 0x50, 0x4c),
    }
}

// the darkest background, also the text on an accent fill
const BG_DEEP: Color = Color::rgb(0x0f, 0x0c, 0x0a);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentColor {
    Cinder,
    Ember,
    Brass,
    Sap,
    Frost,
}

// in the order the system panel shows them and `next` cycles through
pub const ACCENTS: [AccentColor; 5] = [
    AccentColor::Cinder,
    AccentColor::Ember,
    AccentColor::Brass,
    AccentColor::Sap,
    AccentColor::Frost,
];

impl AccentColor {
    pub fn name(self) -> &'static str {
        match self {
            AccentColor::Cinder => "cinder",
            AccentColor::Ember => "ember",
            AccentColor::Brass => "brass",
            AccentColor::Sap => "sap",
            AccentColor::Frost => "frost",
        }
    }

    pub const fn color(self) -> Color {
        match self {
            AccentColor::Cinder => Color::rgb(0xd1, 0x76, 0x6e),
            AccentColor::Ember => Color::rgb(0xea, 0x98, 0x75),
            AccentColor::Brass => Color::rgb(0xfc, 0xba, 0x81),
            AccentColor::Sap => Color::rgb(0x99, 0xaf, 0x6b),
            AccentColor::Frost => Color::rgb(0x4e, 0x89, 0xa2),
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        ACCENTS
            .into_iter()
            .find(|accent| accent.name().eq_ignore_ascii_case(name.trim()))
    }

    fn next(self) -> Self {
        let index = ACCENTS
            .iter()
            .position(|accent| *accent == self)
            .unwrap_or(0);

        ACCENTS[(index + 1) % ACCENTS.len()]
    }
}

// the accent in use, kept in a state file so it survives restarts
pub struct Accent {
    color: AccentColor,
}

impl Service for Accent {
    // a file of a few bytes, quick enough for the first view that asks
    fn new() -> Self {
        let color = fs::read_to_string(state::path(STATE))
            .ok()
            .and_then(|name| AccentColor::from_name(&name))
            .unwrap_or(AccentColor::Frost);

        Self { color }
    }

    // only changes when picked, nothing to poll
    fn listen() {}
}

impl Accent {
    pub fn color(&self) -> AccentColor {
        self.color
    }

    // from a click or ipc; a file that can't be written only costs remembering it
    pub fn set(color: AccentColor) {
        Accent::write().color = color;

        if let Err(error) = state::save(STATE, color.name()) {
            eprintln!("theme: couldn't save the accent: {error}");
        }

        write_app_themes();
    }

    pub fn next() {
        let next = Accent::read().color.next();

        Accent::set(next);
    }
}

/*
 * the theme files of the apps that follow the shell, in its colors and accent;
 * called at launch, so the files are there before an app first reads them, and
 * after every new accent. a file that can't be written only leaves that app on
 * the colors it has
 */
pub fn write_app_themes() {
    let colors = theme();

    if let Err(error) = state::save(STRATA_THEME, &strata_theme(&colors)) {
        eprintln!("theme: couldn't write strata's theme: {error}");
    }

    if let Err(error) = state::save(AOIDE_THEME, &aoide_theme(&colors)) {
        eprintln!("theme: couldn't write aoide's theme: {error}");
    }
}

/*
 * strata's nine interface colors and five syntax colors (its docs/themes.md),
 * mapped as the shell uses them: panel fill as background, the selected-row
 * fill as selection and border; syntax as cendre colors code, every literal sap
 */
fn strata_theme(theme: &Theme) -> String {
    let colors = [
        ("background", theme.bg0),
        ("surface", theme.bg1),
        ("text", theme.fg),
        ("accent", theme.accent),
        ("danger", theme.error),
        ("muted", theme.bg2),
        ("highlight", theme.bg3),
        ("border", theme.bg3),
        ("dim_text", theme.fg_dim),
        ("syntax_keyword", AccentColor::Cinder.color()),
        ("syntax_string", AccentColor::Sap.color()),
        ("syntax_constant", AccentColor::Sap.color()),
        ("syntax_type", AccentColor::Frost.color()),
        ("syntax_preprocessor", AccentColor::Cinder.color()),
    ];

    colors.iter().fold(
        String::from(
            "# written by pyrrha (src/theme.rs) on every accent change\nname = \"Cendre\"\n",
        ),
        |file, (key, color)| file + &format!("{key} = \"{}\"\n", color.hex()),
    )
}

/*
 * aoide's nineteen color roles and the colors of its bars (the cendre theme in
 * its contrib/themes, which this follows), mapped as the shell uses them: the
 * accent for everything that stands out (the active source, the playing track,
 * the played part of the progress bar, matches, the play icon), the
 * selected-row fill under the cursor row, and no status colors but warning
 * and error. the background stays the terminal's own, so the player meets
 * the terminal's padding without an edge. the bars alone don't follow the
 * accent: a level meter from ok green through warning to error
 */
fn aoide_theme(theme: &Theme) -> String {
    let roles = [
        ("accent", theme.accent),
        ("playing", theme.accent),
        ("progress_done", theme.accent),
        ("match_bg", theme.accent),
        ("success", theme.accent),
        ("text", theme.fg),
        ("dimmed", theme.fg_dim),
        ("title", theme.fg),
        ("border", theme.gutter),
        ("selection_fg", theme.fg),
        ("selection_bg", theme.bg3),
        ("visual", theme.bg2),
        ("match_fg", theme.on_accent),
        ("progress_remaining", theme.bg4),
        ("info", theme.fg),
        ("warning", theme.warning),
        ("error", theme.error),
        ("attention", theme.warning),
    ];

    let bars = [OK, theme.warning, theme.error]
        .map(|color| format!("\"{}\"", color.hex()))
        .join(", ");

    let file = roles.iter().fold(
        String::from(
            "# written by pyrrha (src/theme.rs) on every accent change\nbackground = \"default\"\n",
        ),
        |file, (role, color)| file + &format!("{role} = \"{}\"\n", color.hex()),
    );

    file + &format!(
        "\n[viz]\ncolors = [{bars}]\npeak_color = \"{}\"\n",
        theme.fg.hex()
    )
}

/*
 * `amane ipc call accent sap` sets it, `next` cycles, nothing prints the one in
 * use; runs on the draw thread like every ipc handler
 */
pub fn accent_ipc(arguments: &[String]) -> String {
    let Some(argument) = arguments.first() else {
        return String::from(Accent::read().color.name());
    };

    if argument == "next" {
        Accent::next();

        return String::from(Accent::read().color.name());
    }

    match AccentColor::from_name(argument) {
        Some(color) => {
            Accent::set(color);

            String::from(color.name())
        }
        None => {
            let names: Vec<&str> = ACCENTS.iter().map(|accent| accent.name()).collect();

            format!(
                "unknown accent '{argument}', pick one of: {}",
                names.join(", ")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_are_found_by_name_however_written() {
        let first = ACCENTS[0];

        assert_eq!(AccentColor::from_name(first.name()), Some(first));
        assert_eq!(
            AccentColor::from_name(&format!("  {}  ", first.name().to_uppercase())),
            Some(first)
        );
        assert_eq!(AccentColor::from_name("no such accent"), None);
    }

    #[test]
    fn strata_gets_the_picked_accent_and_the_shell_colors() {
        let mut colors = theme();
        colors.accent = AccentColor::Sap.color();

        let file = strata_theme(&colors);

        assert!(file.contains("name = \"Cendre\"\n"));
        assert!(file.contains("accent = \"#99af6b\"\n"));
        assert!(file.contains("background = \"#171311\"\n"));
        assert!(file.contains("syntax_type = \"#4e89a2\"\n"));
        assert_eq!(file.lines().filter(|line| line.contains(" = ")).count(), 15);
    }

    #[test]
    fn aoide_gets_the_picked_accent_wherever_something_stands_out() {
        let mut colors = theme();
        colors.accent = AccentColor::Sap.color();

        let file = aoide_theme(&colors);

        for role in ["accent", "playing", "progress_done", "match_bg", "success"] {
            assert!(file.contains(&format!("{role} = \"#99af6b\"\n")), "{role}");
        }

        // nowhere else, the bars included
        assert_eq!(file.matches("#99af6b").count(), 5);
        assert!(file.contains("background = \"default\"\n"));
        assert!(file.contains("selection_bg = \"#362f2c\"\n"));
        assert!(file.contains("border = \"#4e4641\"\n"));
        assert!(file.contains("attention = \"#f4a21c\"\n"));
        assert!(file.contains("\n[viz]\ncolors = [\"#43b16a\", \"#f4a21c\", \"#d25780\"]\n"));
        assert!(file.ends_with("peak_color = \"#e6d5c2\"\n"));

        // every role aoide has, each once, all before the bars' table
        let roles = file.split("[viz]").next().unwrap_or_default();

        assert_eq!(
            roles.lines().filter(|line| line.contains(" = ")).count(),
            19
        );
    }

    #[test]
    fn next_goes_round_every_accent() {
        let mut accent = ACCENTS[0];

        for expected in ACCENTS.iter().skip(1).chain(ACCENTS.iter().take(1)) {
            accent = accent.next();

            assert_eq!(accent, *expected);
        }
    }
}
