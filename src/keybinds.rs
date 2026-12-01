/*
 * mango's keybinds, read from its config for the keybind sheet: every bind and
 * mousebind line, under the first line of the comment block above it (cut at a
 * , : ; or (), with what it does in words
 *
 * binds in a row that differ only in their last word fold into one line, like
 * Super+H L K J "focus left/right/up/down" or Super+1–9 "workspace 1–9"; spawn
 * binds never fold, their commands are too different to read as one
 *
 * keys the keyboard here doesn't have (XF86 media keys) are left out
 *
 * under clotho (src/compositor.rs) the binds come from its socket instead
 * (`get bindings`, parse_clotho), in sections of its own, worded and folded
 * the same way
 */

use std::path::PathBuf;

use crate::json::{self, Value};
use crate::settings;

// a line of the sheet: the keys to press and what they do
#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    pub keys: String,
    pub action: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub binds: Vec<Bind>,
}

// for binds that come before any comment
const UNTITLED: &str = "general";

// a heading is cut at the first of these, so "tag: move client…" reads "tag"
const HEADING_ENDS: [char; 4] = [',', ':', ';', '('];

// where mango reads its config; ~/.config/mango links to the dotfiles, so edits show at once
pub fn config_path() -> PathBuf {
    settings::config_home().join("mango").join("config.conf")
}

// one bind as read, before folding
struct Raw {
    modifiers: Vec<&'static str>,
    key: String,
    dispatcher: String,
    action: String,
}

pub fn parse(config: &str) -> Vec<Section> {
    let mut sections: Vec<(String, Vec<Raw>)> = Vec::new();

    // the heading the next bind starts a section under
    let mut pending: Option<String> = None;

    // whether the next bind goes into the last section
    let mut appending = false;

    let mut previous_was_comment = false;

    for line in config.lines() {
        let line = line.trim();

        if let Some(comment) = line.strip_prefix('#') {
            // only a block's first line names it
            if !previous_was_comment {
                pending = heading(comment);
                appending = false;
            }

            previous_was_comment = true;

            continue;
        }

        previous_was_comment = false;

        if line.is_empty() {
            continue;
        }

        let Some((name, value)) = line.split_once('=') else {
            continue;
        };

        let name = name.trim();

        if !is_bind(name) {
            // an option between binds ends their section
            pending = None;
            appending = false;

            continue;
        }

        let Some(raw) = read_bind(value) else {
            continue;
        };

        if !appending || sections.is_empty() {
            let title = pending.take().unwrap_or_else(|| String::from(UNTITLED));

            sections.push((title, Vec::new()));
            appending = true;
        }

        if let Some((_, binds)) = sections.last_mut() {
            binds.push(raw);
        }
    }

    sections
        .into_iter()
        .map(|(title, raws)| Section {
            title,
            binds: fold(&raws),
        })
        .filter(|section| !section.binds.is_empty())
        .collect()
}

// bind, bindl, bindr and the like, and mousebind; not axis or gesture binds
fn is_bind(name: &str) -> bool {
    name.starts_with("bind") || name == "mousebind"
}

/*
 * the first line of a comment block as a heading; None for a commented-out
 * setting like "bind=Alt,1,tagsilent,1", whose first word has an =
 */
fn heading(comment: &str) -> Option<String> {
    let comment = comment.trim();
    let first_word = comment.split_whitespace().next()?;

    if first_word.contains('=') {
        return None;
    }

    let cut = comment.find(HEADING_ENDS).unwrap_or(comment.len());
    let title = comment[..cut].trim();

    (!title.is_empty()).then(|| String::from(title))
}

// "SUPER+SHIFT,h,move_client,left"; None for keys this keyboard doesn't have
fn read_bind(value: &str) -> Option<Raw> {
    let mut parts = value.splitn(4, ',');

    let modifiers = parts.next()?.trim();
    let key = parts.next()?.trim();
    let dispatcher = parts.next()?.trim();

    // a spawned command keeps its own commas
    let arguments = parts.next().unwrap_or("").trim();

    if key.is_empty() || key.starts_with("XF86") {
        return None;
    }

    Some(Raw {
        modifiers: modifier_names(modifiers),
        key: key_name(key),
        dispatcher: String::from(dispatcher),
        action: describe(dispatcher, arguments),
    })
}

// in the same order whichever way the config writes them
const MODIFIER_ORDER: [&str; 4] = ["Super", "Ctrl", "Alt", "Shift"];

fn modifier_names(modifiers: &str) -> Vec<&'static str> {
    let named: Vec<&'static str> = modifiers
        .split('+')
        .filter_map(
            |modifier| match modifier.trim().to_ascii_lowercase().as_str() {
                "super" | "logo" | "mod4" => Some("Super"),
                "ctrl" | "control" => Some("Ctrl"),
                "alt" | "mod1" => Some("Alt"),
                "shift" => Some("Shift"),
                _ => None,
            },
        )
        .collect();

    MODIFIER_ORDER
        .into_iter()
        .filter(|modifier| named.contains(modifier))
        .collect()
}

fn key_name(key: &str) -> String {
    let name = match key {
        "equal" => "=",
        "minus" => "-",
        "plus" => "+",
        "backslash" => "\\",
        "slash" => "/",
        "bracketleft" => "[",
        "bracketright" => "]",
        "comma" => ",",
        "period" => ".",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "space" => "Space",
        "Return" => "Enter",
        "Escape" => "Esc",
        "Left" => "←",
        "Right" => "→",
        "Up" => "↑",
        "Down" => "↓",
        "btn_left" => "Left button",
        "btn_right" => "Right button",
        "btn_middle" => "Middle button",
        _ if key.chars().count() == 1 => return key.to_uppercase(),
        _ => key,
    };

    String::from(name)
}

const PANEL_TOGGLE: &str = "amane ipc call panel toggle ";
const MEDIA: &str = "amane ipc call media ";
const BRIGHTNESS: &str = "amane ipc call brightness ";
const RECORD_MENU: &str = "amane ipc call record menu";

fn describe(dispatcher: &str, arguments: &str) -> String {
    if dispatcher == "spawn" || dispatcher == "spawn_shell" {
        return describe_command(arguments);
    }

    let arguments: Vec<&str> = arguments
        .split(',')
        .map(str::trim)
        .filter(|argument| !argument.is_empty())
        .collect();

    let first = arguments.first().copied().unwrap_or("");

    let fixed = match dispatcher {
        "reload_config" => "reload mango's config",
        "quit" => "quit mango",
        "killclient" => "close window",
        "viewtoleft" => "workspace left",
        "viewtoright" => "workspace right",
        "viewtoleft_have_client" => "workspace with windows left",
        "viewtoright_have_client" => "workspace with windows right",
        "tagtoleft" => "window to workspace left",
        "tagtoright" => "window to workspace right",
        "toggleglobal" => "show window on every workspace",
        "togglejump" => "jump to a window",
        "togglefloating" => "float window",
        "togglemaximizescreen" => "maximize window",
        "togglefullscreen" => "fullscreen",
        "togglefakefullscreen" => "fake fullscreen",
        "minimized" => "minimize window",
        "restore_minimized" => "restore minimized window",
        "toggleoverlay" => "keep window on top",
        "toggle_scratchpad" => "scratchpad",
        "switch_proportion_preset" => "cycle window width",
        _ => "",
    };

    if !fixed.is_empty() {
        return String::from(fixed);
    }

    match dispatcher {
        "focusdir" => format!("focus {first}"),
        "move_client" | "exchange_client" => format!("move window {first}"),
        "scroller_stack" => format!("stack window {first}"),
        "view" => format!("workspace {first}"),
        "tag" => format!("window to workspace {first}"),
        "tagsilent" => format!("send window to workspace {first}"),
        "set_proportion" => match first.parse::<f32>() {
            Ok(proportion) => format!("window width {}%", (proportion * 100.0).round()),
            Err(_) => format!("window width {first}"),
        },
        "resizewin" => format!("resize {}", resize_direction(&arguments)),
        "moveresize" if first == "curmove" => String::from("drag to move window"),
        "moveresize" if first == "curresize" => String::from("drag to resize window"),
        _ => {
            let name = dispatcher.replace('_', " ");

            if arguments.is_empty() {
                name
            } else {
                format!("{name} {}", arguments.join(" "))
            }
        }
    }
}

// resizewin's "-50,+0": which way the window grows or shrinks
fn resize_direction(arguments: &[&str]) -> &'static str {
    let amount = |index: usize| {
        arguments
            .get(index)
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(0)
    };

    match (amount(0), amount(1)) {
        (x, _) if x < 0 => "narrower",
        (x, _) if x > 0 => "wider",
        (_, y) if y < 0 => "shorter",
        (_, y) if y > 0 => "taller",
        _ => "",
    }
}

// a spawned command: the shell's own ipc and wpctl in words, anything else as the program
fn describe_command(command: &str) -> String {
    let command = command.trim();

    if let Some(panel) = command.strip_prefix(PANEL_TOGGLE) {
        let named = match panel.trim() {
            "launcher" => "app launcher",
            "layout" => "layout picker",
            "screenshot" => "screenshot menu",
            "session" => "session menu (log out, …)",
            "keybinds" => "this keybind sheet",
            other => return format!("{other} panel"),
        };

        return String::from(named);
    }

    if let Some(media) = command.strip_prefix(MEDIA) {
        return match media.trim() {
            "play-pause" => String::from("play / pause"),
            "next" => String::from("next track"),
            "previous" => String::from("previous track"),
            other => format!("media {other}"),
        };
    }

    if command == RECORD_MENU {
        return String::from("screenshot menu, or stop recording");
    }

    if let Some(direction) = command.strip_prefix(BRIGHTNESS) {
        return format!("brightness {}", direction.trim());
    }

    if command.starts_with("wpctl") {
        let microphone = command.contains("SOURCE");

        if command.contains("set-mute") {
            return String::from(if microphone {
                "mute microphone"
            } else {
                "mute"
            });
        }

        if command.contains("set-volume") {
            let direction = if command.ends_with('-') { "down" } else { "up" };
            let what = if microphone { "mic volume" } else { "volume" };

            return format!("{what} {direction}");
        }
    }

    let program = command
        .split_whitespace()
        .next()
        .and_then(|program| program.rsplit('/').next())
        .unwrap_or(command);

    format!("run {program}")
}

/*
 * folds runs of binds with the same modifiers and dispatcher whose actions
 * differ only in their last word; spawn binds stay one per line
 */
fn fold(raws: &[Raw]) -> Vec<Bind> {
    let mut binds = Vec::new();
    let mut start = 0;

    while start < raws.len() {
        let mut end = start + 1;

        while end < raws.len() && folds_with(&raws[start], &raws[end]) {
            end += 1;
        }

        binds.push(join(&raws[start..end]));

        start = end;
    }

    binds
}

fn folds_with(first: &Raw, other: &Raw) -> bool {
    let spawns = first.dispatcher.starts_with("spawn");

    !spawns
        && first.modifiers == other.modifiers
        && first.dispatcher == other.dispatcher
        && first.action != other.action
        && matches!(
            (split_last_word(&first.action), split_last_word(&other.action)),
            (Some((a, _)), Some((b, _))) if a == b
        )
}

// "focus left" into ("focus", "left"); None for one word
fn split_last_word(action: &str) -> Option<(&str, &str)> {
    action.rsplit_once(' ')
}

fn join(raws: &[Raw]) -> Bind {
    let first = &raws[0];

    if raws.len() == 1 {
        return Bind {
            keys: keys(&first.modifiers, &first.key),
            action: first.action.clone(),
        };
    }

    let (prefix, _) = split_last_word(&first.action).unwrap_or(("", ""));

    let words: Vec<&str> = raws
        .iter()
        .filter_map(|raw| split_last_word(&raw.action).map(|(_, word)| word))
        .collect();

    let pressed: Vec<&str> = raws.iter().map(|raw| raw.key.as_str()).collect();

    // keys 1 to 9 for workspaces 1 to 9 read as a range
    if let Some(range) = number_range(&words)
        && number_range(&pressed).as_deref() == Some(range.as_str())
    {
        return Bind {
            keys: keys(&first.modifiers, &range),
            action: format!("{prefix} {range}"),
        };
    }

    Bind {
        keys: keys(&first.modifiers, &pressed.join(" ")),
        action: format!("{prefix} {}", words.join("/")),
    }
}

// "1", "2", … "9" as "1–9", when they count up one at a time
fn number_range(words: &[&str]) -> Option<String> {
    let numbers: Vec<u32> = words
        .iter()
        .map(|word| word.parse().ok())
        .collect::<Option<_>>()?;

    let counts_up = numbers.windows(2).all(|pair| pair[1] == pair[0] + 1);

    match (numbers.first(), numbers.last()) {
        (Some(first), Some(last)) if counts_up && numbers.len() > 2 => {
            Some(format!("{first}–{last}"))
        }
        _ => None,
    }
}

fn keys(modifiers: &[&str], key: &str) -> String {
    if modifiers.is_empty() {
        return String::from(key);
    }

    format!("{}+{key}", modifiers.join("+"))
}

// clotho's sections in the sheet's order; its binds have no comments to name them
const CLOTHO_SECTIONS: [&str; 5] = ["windows", "workspaces", "programs", "session", UNTITLED];

/*
 * clotho's `get bindings` line as the sheet's sections:
 *
 *   [{"keys":"mod+shift+1","modifier":"super","action":"move_to_workspace","arg":1}, ...]
 *
 * "mod" in the keys is whatever "modifier" says. clotho lists every workspace
 * bind next to its move, so the binds are put in order by what they do first
 * (keeping clotho's order among the same kind), which lets 1 to 9 fold into one
 * line. None when it isn't such a list
 */
pub fn parse_clotho(line: &str) -> Option<Vec<Section>> {
    let Value::List(entries) = json::parse(line)? else {
        return None;
    };

    let mut placed: Vec<((usize, usize), Raw)> = entries
        .iter()
        .filter_map(|entry| {
            let action = entry.get("action").text();

            let (modifiers, key) =
                clotho_keys(entry.get("keys").text(), entry.get("modifier").text())?;

            let (section, place, kind) = clotho_place(action);

            let raw = Raw {
                modifiers,
                key,
                dispatcher: String::from(kind.unwrap_or(action)),
                action: describe_clotho(action, entry.get("arg")),
            };

            Some(((section, place), raw))
        })
        .collect();

    // a stable sort, so binds of one kind keep clotho's order
    placed.sort_by_key(|(place, _)| *place);

    let mut sections: Vec<Vec<Raw>> = CLOTHO_SECTIONS.iter().map(|_| Vec::new()).collect();

    for ((section, _), raw) in placed {
        sections[section].push(raw);
    }

    Some(
        CLOTHO_SECTIONS
            .iter()
            .zip(sections)
            .map(|(title, raws)| Section {
                title: String::from(*title),
                binds: fold(&raws),
            })
            .filter(|section| !section.binds.is_empty())
            .collect(),
    )
}

/*
 * "mod+shift+1" with mod meaning super: the modifiers and key the way mango's
 * binds show them; None for keys this keyboard doesn't have, like mango's
 */
fn clotho_keys(keys: &str, modifier: &str) -> Option<(Vec<&'static str>, String)> {
    let (modifiers, key) = keys.rsplit_once('+').unwrap_or(("", keys));

    if key.is_empty() || key.starts_with("XF86") {
        return None;
    }

    let resolved: Vec<&str> = modifiers
        .split('+')
        .map(|name| if name == "mod" { modifier } else { name })
        .collect();

    Some((modifier_names(&resolved.join("+")), key_name(key)))
}

/*
 * a clotho action's section in CLOTHO_SECTIONS, its place there, and the kind
 * that folds (focus left and right are one kind); None folds by the action's
 * own name
 */
fn clotho_place(action: &str) -> (usize, usize, Option<&'static str>) {
    match action {
        "focus_left" | "focus_right" => (0, 0, Some("focus")),
        "move_column_left" | "move_column_right" => (0, 1, Some("move_column")),
        "cycle_width" => (0, 2, None),
        "close_window" => (0, 3, None),
        "workspace" => (1, 0, None),
        "move_to_workspace" => (1, 1, None),
        "spawn_terminal" => (2, 0, None),
        // spawn binds never fold (folds_with), like mango's
        "spawn" => (2, 1, None),
        "quit" => (3, 0, None),
        _ => (4, 0, None),
    }
}

// a clotho action in the words mango's binds use; a spawned command as describe_command words it
fn describe_clotho(action: &str, argument: &Value) -> String {
    let number = argument.number().map(|number| number.to_string());

    let fixed = match action {
        "close_window" => "close window",
        "focus_left" => "focus left",
        "focus_right" => "focus right",
        "move_column_left" => "move window left",
        "move_column_right" => "move window right",
        "cycle_width" => "cycle window width",
        "spawn_terminal" => "open a terminal",
        "quit" => "quit clotho",
        _ => "",
    };

    if !fixed.is_empty() {
        return String::from(fixed);
    }

    let argument = number.unwrap_or_else(|| String::from(argument.text()));

    match action {
        "workspace" => format!("workspace {argument}"),
        "move_to_workspace" => format!("window to workspace {argument}"),
        "spawn" => describe_command(&argument),
        _ if argument.is_empty() => action.replace('_', " "),
        _ => format!("{} {argument}", action.replace('_', " ")),
    }
}

/*
 * whether every word of the search is somewhere in the bind's keys, its
 * action or its section's title, ignoring case
 */
pub fn matches(query: &str, title: &str, bind: &Bind) -> bool {
    let text = format!("{title} {} {}", bind.keys, bind.action).to_lowercase();

    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(keys: &str, action: &str) -> Bind {
        Bind {
            keys: String::from(keys),
            action: String::from(action),
        }
    }

    #[test]
    fn binds_go_under_the_first_line_of_the_comment_above() {
        let config = "\
# switch window focus
# more about it
bind=SUPER,h,focusdir,left

# resize window
bind=CTRL+ALT,h,resizewin,-50,+0
";
        let sections = parse(config);

        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "switch window focus");
        assert_eq!(sections[0].binds, vec![bind("Super+H", "focus left")]);
        assert_eq!(
            sections[1].binds,
            vec![bind("Ctrl+Alt+H", "resize narrower")]
        );
    }

    #[test]
    fn headings_are_cut_and_commented_settings_are_not_headings() {
        assert_eq!(
            heading(" brightness, through the shell"),
            Some(String::from("brightness"))
        );
        assert_eq!(heading(" tag: move client"), Some(String::from("tag")));
        assert_eq!(heading(" bind=Alt,1,tagsilent,1"), None);
    }

    #[test]
    fn an_option_between_binds_ends_the_section() {
        let config = "\
# layouts
tag_rule=id:1,layout_name:scroller

bind=SUPER,q,killclient,
";
        let sections = parse(config);

        assert_eq!(sections[0].title, UNTITLED);
        assert_eq!(sections[0].binds, vec![bind("Super+Q", "close window")]);
    }

    #[test]
    fn missing_keys_are_left_out_and_empty_sections_dropped() {
        let config = "\
# media keys
bindl=NONE,XF86AudioMute,spawn,wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle
";
        assert!(parse(config).is_empty());
    }

    #[test]
    fn directions_and_numbers_fold() {
        let config = "\
# move
bind=SUPER,h,focusdir,left
bind=SUPER,l,focusdir,right
bind=SUPER,1,view,1,0
bind=SUPER,2,view,2,0
bind=SUPER,3,view,3,0
bind=SUPER+SHIFT,1,tag,1,0
";
        let sections = parse(config);

        assert_eq!(
            sections[0].binds,
            vec![
                bind("Super+H L", "focus left/right"),
                bind("Super+1–3", "workspace 1–3"),
                bind("Super+Shift+1", "window to workspace 1"),
            ]
        );
    }

    #[test]
    fn spawns_never_fold() {
        let config = "\
bind=SUPER,b,spawn,qutebrowser
bind=SUPER,t,spawn,foot
";
        assert_eq!(
            parse(config)[0].binds,
            vec![
                bind("Super+B", "run qutebrowser"),
                bind("Super+T", "run foot")
            ]
        );
    }

    #[test]
    fn the_shell_and_wpctl_read_as_words() {
        assert_eq!(
            describe_command("amane ipc call panel toggle wallpaper"),
            "wallpaper panel"
        );
        assert_eq!(describe_command("amane ipc call media next"), "next track");
        assert_eq!(
            describe_command("wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+"),
            "volume up"
        );
        assert_eq!(
            describe_command("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"),
            "mute microphone"
        );
        assert_eq!(describe_command("/usr/bin/foot -e htop"), "run foot");
    }

    #[test]
    fn modifiers_and_keys_read_the_same_whichever_way_they_are_written() {
        assert_eq!(
            modifier_names("alt+super+ctrl"),
            vec!["Super", "Ctrl", "Alt"]
        );
        assert_eq!(modifier_names("NONE"), Vec::<&str>::new());
        assert_eq!(key_name("bracketleft"), "[");
        assert_eq!(key_name("I"), "I");
        assert_eq!(key_name("Left"), "←");
    }

    #[test]
    fn a_search_needs_every_word_somewhere() {
        let volume = bind("Super+=", "volume up");

        assert!(matches("vol super", "volume and media", &volume));
        assert!(matches("MEDIA", "volume and media", &volume));
        assert!(!matches("volume down", "volume and media", &volume));
        assert!(matches("", "anything", &volume));
    }

    // clotho's defaults with super as mod, workspaces cut to three, and two binds of a config
    const CLOTHO_BINDINGS: &str = r#"[{"keys":"mod+Return","modifier":"super","action":"spawn_terminal","arg":null},{"keys":"mod+q","modifier":"super","action":"close_window","arg":null},{"keys":"mod+h","modifier":"super","action":"focus_left","arg":null},{"keys":"mod+l","modifier":"super","action":"focus_right","arg":null},{"keys":"mod+shift+h","modifier":"super","action":"move_column_left","arg":null},{"keys":"mod+shift+l","modifier":"super","action":"move_column_right","arg":null},{"keys":"mod+r","modifier":"super","action":"cycle_width","arg":null},{"keys":"mod+shift+e","modifier":"super","action":"quit","arg":null},{"keys":"mod+1","modifier":"super","action":"workspace","arg":1},{"keys":"mod+shift+1","modifier":"super","action":"move_to_workspace","arg":1},{"keys":"mod+2","modifier":"super","action":"workspace","arg":2},{"keys":"mod+shift+2","modifier":"super","action":"move_to_workspace","arg":2},{"keys":"mod+3","modifier":"super","action":"workspace","arg":3},{"keys":"mod+shift+3","modifier":"super","action":"move_to_workspace","arg":3},{"keys":"mod+b","modifier":"super","action":"spawn","arg":"librewolf"},{"keys":"ctrl+alt+slash","modifier":"super","action":"spawn","arg":"amane ipc call panel toggle keybinds"}]"#;

    #[test]
    fn clothos_binds_read_like_mangos() {
        let sections = parse_clotho(CLOTHO_BINDINGS).expect("a bindings list");

        let titles: Vec<&str> = sections
            .iter()
            .map(|section| section.title.as_str())
            .collect();

        assert_eq!(titles, ["windows", "workspaces", "programs", "session"]);

        assert_eq!(
            sections[0].binds,
            vec![
                bind("Super+H L", "focus left/right"),
                bind("Super+Shift+H L", "move window left/right"),
                bind("Super+R", "cycle window width"),
                bind("Super+Q", "close window"),
            ]
        );
        assert_eq!(
            sections[1].binds,
            vec![
                bind("Super+1–3", "workspace 1–3"),
                bind("Super+Shift+1–3", "window to workspace 1–3"),
            ]
        );
        assert_eq!(
            sections[2].binds,
            vec![
                bind("Super+Enter", "open a terminal"),
                bind("Super+B", "run librewolf"),
                bind("Ctrl+Alt+/", "this keybind sheet"),
            ]
        );
        assert_eq!(
            sections[3].binds,
            vec![bind("Super+Shift+E", "quit clotho")]
        );
    }

    #[test]
    fn clothos_mod_is_whatever_it_says() {
        let line = r#"[{"keys":"mod+h","modifier":"alt","action":"focus_left","arg":null},{"keys":"mod+XF86AudioMute","modifier":"alt","action":"spawn","arg":"wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"},{"keys":"F1","modifier":"alt","action":"new_thing","arg":"x"}]"#;

        let sections = parse_clotho(line).expect("a bindings list");

        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].binds, vec![bind("Alt+H", "focus left")]);
        assert_eq!(sections[1].title, UNTITLED);
        assert_eq!(sections[1].binds, vec![bind("F1", "new thing x")]);
    }

    #[test]
    fn anything_but_a_list_is_not_clothos_binds() {
        assert!(parse_clotho(r#"{"error":"unknown command"}"#).is_none());
        assert!(parse_clotho("").is_none());
        assert_eq!(parse_clotho("[]"), Some(Vec::new()));
    }
}
