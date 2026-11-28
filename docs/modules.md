# Pyrrha: module map

What each file in `src/` does. Section numbers like "see 5.6" refer to
`subsystems.md`.

`src/main.rs` declares the modules, starts the background pieces
(`session::watch_logind`, the bluetooth agent, clipboard recording, notification
history, the osd watcher) and registers the IPC handlers (from the table in
`ipc.rs`, `ipc::COMMANDS`: name, handler, argument hint, description; a new
handler goes there, and the launcher's `!` mode lists it too) and windows. Windows
are made per monitor; the order matters for stacking: wallpaper first, then the
bar, backdrop, notification popups, osd, every panel, and the lock screen.

**Bar and always-there windows**
- `bar.rs`: the top bar (`bar::HEIGHT`, 32 px, reserves its space; the
  backdrop starts below it). Workspaces of its own
  monitor (wide accent block for the shown one, dots for urgent; width and
  color animate on a switch, see 5.11; all dimmed dots while mango's
  overview is open, see 37), the layout
  symbol `[S]` (opens the layout picker), the clock (opens the calendar),
  and icons: a red privacy dot while recording or sharing the screen, an orange
  `theme.warning` dot while the idle timers are off (opens the system panel), audio, network with a VPN shield badge, bluetooth, and the NixOS
  snowflake (opens the system panel, accent while a critical notification is in the center).
- `clock.rs`: the `Clock` service, waking at each minute with
  `clock_nanosleep` on `CLOCK_REALTIME`; the bar's clock text ("17:05 Wed 11
  Nov | 󰖙 4°", the weather once a forecast is in; English whatever `LC_TIME`
  says, like the calendar). `local_now()`
  reads the local time through libc `localtime_r` (`time()`, `stamp()` for
  file names); use it instead of running `date`.
- `lock.rs`: the lock screen (amane's session lock + PAM): clock, date, user,
  password box; the wallpaper blurred and darkened behind it; aoide's bars
  along the bottom while it plays (`bars`, `bar`).
- `visualizer.rs`: the `Visualizer` service: the aoide music player's bars
  for the lock screen, read from `aoide viz` while the lock view draws
  (`watched()`); `segment_color` for a bar's blocks. Tests: `visualizer::`.
- `wallpaper.rs`: the `Wallpaper` service and the background-layer window per
  monitor (see 5.6).
- `wallpaper_copies.rs`: the `Copies` service: ready-sized copies of the
  wallpapers made with ffmpeg in `~/.cache/pyrrha/wallpapers` (a picker tile,
  and one per monitor at its physical size), so amane never decodes a
  wallpaper at full size (item 54, see 5.6). Its `listen()` is the worker:
  one ffmpeg at a time, the shown wallpaper first; `refresh()` asks for
  another pass. Views ask `screen`/`tile`, which answer `Prepared`.
- `desktop.rs`: the page drawn on that window, over the picture or None, in
  one of several designs: `Design` (list and names), the `Desktop` service
  (`current`/`shown`, kept in the `desktop` state file), `Moment` (time, date,
  weather, the UTC instant and offset, the weather's place; read once) and
  `Page` (a size; designs scale from a 1440 high reference, so the picker
  draws the same function as thumbnails). Shared: corner ticks, `placed`,
  `date_line`, `short_date`, `in_days`, `date_after`, `Random` (xorshift,
  seeded by the day and a salt per design, so generative pieces hold all
  day) and `signature` (the art designs' small time). Rectangles and text
  only, nothing rotated (`docs/amane.md`, Canvas). See 5.6.
  - `desktop/sky.rs`: the moon's age, phase, light and lit side (mean lunar
    month from a known new moon).
  - `desktop/ledger.rs`: time, accent rule, date line, 24 hour cells.
  - `desktop/almanac.rs`: the year as 12 rows of day cells (gone, weekends
    lighter, today in the accent) beside the time and date.
  - `desktop/prompt.rs`: a terminal session: `$ now` (time, date, week,
    weather, uptime from `/proc/uptime`) and `$ left` (today, week, year), an
    accent block cursor.
  - `desktop/lunar.rs`: the moon tonight as a disc of rounded slices, its
    phase, light and age, the next full and new moon, a lunar-month strip.
  - `desktop/forecast.rs`: the fetched weather (`Moment::forecast`): now, the
    next 24 h as temperature bars with rain in the accent, the week as
    low–high range bars on one scale.
  - `desktop/epoch.rs`: a binary clock and the minute as unix time, julian
    day, iso week and ordinal date, swatch .beat, decimal, hexadecimal and
    mars time.
  - `desktop/orbit.rs`: the earth's distance from the sun (kepler, mean
    elements), light time, speed, distance since new year, next perihelion
    or aphelion; a distance gauge and the year's way around the sun.
  - `Design::None` draws nothing (no ticks, no time): mango's `root_color`;
    its picker tile is the crossed-out glyph like the wallpapers' None.
  - `desktop/ridges.rs` (art): five hills of vertical strokes, light far to
    dark near, each a sum of three seeded waves, an accent sun behind. Each
    stroke stops where a nearer hill starts (`visible_spans`), so soft edges
    at fractional positions never stack. The first version, where every
    stroke ran to the page's bottom, is in git history (`archive/desktop/`,
    source and a screenshot, removed after commit a24f5b0).
  - `desktop/pines.rs` (art): a pine forest at night, four rows far to near
    (`bg4` to `bg1`) on their own ground bands, trees as stacked tiers
    narrowing to the tip (`tree_bars`), an accent moon half behind the far
    row, faint stars. Same-coloured shapes overlap rather than meet edge to
    edge (tiers reach into the ground), so no light seams at fractional
    positions; no trunks, which let the sky show as dashed lines.
  - `desktop/dots.rs` (art): dot paper, 3 px dots 40 px apart (at
    1440 high) below the bar, centred (`grid`), a `Row` per line in one
    `Column`, each shaded between `bg2` and `bg4` from a fixed seed (`shade`,
    `mix`); one dot in the accent for the time of day, in reading order
    (`time_dot`); the small time; no corner ticks (`Design::framed`).
- `osd.rs`: the volume/brightness popup and the `media` IPC (see 5.8).
- `notifications/popups.rs`: notification popups, top-right.
- `eye_breaks.rs`: `EyeBreaks` (state file `eye-breaks`, off unless "on"),
  the 20-20-20 cycle on `timer::Cycle`, the system panel's countdown text,
  `restart_cycle()` (called by the lock screen's view), `skip()` and the
  `eye-breaks skip` IPC, and the popup window, bottom center above the osd,
  whose card takes a click to skip the break (see 5.15).
- `timer.rs`: the reusable timer parts, no services: `Countdown`, `Cycle`
  (repeating phases, catches up after a gap), `remaining` ("14 min",
  "45 s"), and `card` (a timer popup's card, the osd's look). Meant for
  item 32 (timers, pomodoro) too. Tests: `timer::`.

**Panels** (`src/panels/`)
- `mod.rs`: the panel registry, `Panels` service, `panel()` wrapper for every
  panel window, the `panel` IPC, `is_focused`/`focused_output`.
- `backdrop.rs`: the transparent click-outside-to-close window.
- `hints.rs`: `?` shows each button's key for 2 s.
- `ui.rs`: shared pieces: `BUTTON` (28), `PADDING` (12), `SIDES`,
  `CORNER_WIDTH` (400), `corner()` (top-right panel window), `frame()`,
  `title()`, `heading(t, text, height)`, `button`, `key_button`,
  `key_button_colored`, `key_text_button`, `icon_button_colored`, `switch`,
  `slider(t, width, value, dimmed, on_change)`,
  `meter(t, width, percent, dimmed)`; and for building panels: `header(title,
  buttons)`, `note(t, text, height)`, `line(height, text)`, `card(t, height,
  parts)`, `error_line(t, text, button)`, `list_box(t, rows)`,
  `text_width(text, size)`, `fit(longest label)` for every text button's
  width (switches size themselves), text sizes `TEXT_SMALL`/`NOTE`/`BODY`/`TITLE`
  (12/13/14/15), `ICON_SIZE` (16), `ICON_REFRESH`. Panels use these rather
  than their own copies.
- `list.rs`: list rows and windowing for picker/menu panels (`Cursor`,
  `ROWS` = 8, rows, footers, `help_row`, `hotkey` for 1–9, `scroll_delta`),
  and the corner panels' highlight lists (`step_highlight`, `follow_window`,
  `highlight_list`, `highlight_delta`). `panels::letter(key)` gives a typed
  letter, lowercased. Search: `fuzzy` scores a match, `ranked` sorts by a
  score with ties in the input's order (launcher modes, layout picker), and
  `name_or_description` ranks a description match below a name match.
- `picker.rs`: the `Picker` trait for search panels (search box, list,
  optional preview and footer, `?` in an empty search shows a help screen).
- `menu.rs`: the `Menu` trait for numbered menus with confirm-twice rows.
- `launcher/` (Picker), one file per mode; a new mode is a `Mode` and `Entry`
  variant in `mod.rs` (the compiler lists every `match` to extend) plus its own
  file. The help is full (6 rows + 2 shared = `ROWS`), so a sixth mode merges
  two help lines or grows `ROWS`.
  - `mod.rs`: reads the prefix (`mode()`), the `Entry` rows, and the `Picker`
    hooks, each handing off to a mode's file; `=sum` goes to `calculator.rs`
    (Enter copies, `copy()` here).
  - `apps.rs`: apps by frecency (`usage.rs`), a match on the program run
    ranking below one on the name.
  - `run.rs`: `>cmd` in the background, `>>cmd` in the settings' terminal;
    each lists its earlier commands under the typed one (`run_history.rs`,
    newest first, fuzzy-filtered), Tab puts one in the box.
  - `panel_names.rs`: `:name` opens a panel (`panels::launchable`, by name or
    `PanelDef::description`).
  - `commands.rs`: `!name args` closes the launcher, then calls an IPC command
    from `ipc::COMMANDS` once it has gone (`panels::until_closed`), posting the
    reply as a notification from a thread where `IpcCommand::notify` or
    `ipc::problem` says so; Tab completes the selected row up to its next word
    from `IpcCommand::options` (the `Picker::complete` hook; Tab never moves the
    selection, in pickers or menus).
- `clipboard.rs` (Picker): cliphist history, × deletes, "Clear history"
  clicked twice, preview pane (`clipboard_preview.rs`).
- `layout.rs` (Picker): mango layouts, the one in use striped.
- `screenshot.rs` (Menu): fullscreen/region × copy/save, region annotate in
  satty (`../screenshot.rs`), and fullscreen/region record
  (`../recording.rs`).
- `session.rs` (Menu): lock, suspend, logout, reboot, shutdown.
- `notifications.rs`: the notification center (live, then "Earlier").
- `network/mod.rs` (+ `vpn_cards.rs`, the Tailscale card and tunnel lines): Wi-Fi (`w` toggles, `r` rescans while on), the list (j/k or
  arrows highlight, Enter clicks), `d` and `f` leave and forget the joined
  network, or `f` the highlighted one once there is a highlight; the
  password box (Escape closes just the box, `back_out`), "No Wi-Fi adapter",
  the Tailscale card (`v` connect, `i` log in, exit nodes), other VPN
  tunnels. Its fixed height is the most the cards above can take plus three
  list rows (`ABOVE_LIST_AT_MOST`).
- `bluetooth.rs`: power `b`, rescan `r`, devices (j/k or arrows, Enter
  clicks, `d` disconnects, `f` forgets), pairing requests (Enter confirms,
  `c` cancels, `x` dismisses a notice or failure).
- `audio.rs`: "Now playing" (`h` `p` `l`), output and input levels (`j`/`k`
  output volume, `J`/`K` (Shift) mic volume, `m` mute, `n` mic mute), device
  lists (4 outputs, 2 inputs, then they scroll), an "Apps" list (3 two-line
  rows, then it scrolls: slider, percent, Mute per playback stream; idle or
  muted dimmed). `Tab` selects the next app, then the output again; `j`/`k`/`m`
  act on the selection, which resets on close (`reset`). `volume_icon`, mic
  icons.
- The network and Bluetooth highlight (`list::step_highlight`,
  `follow_window`): None until a key moves it, then the list is drawn from a
  first row (a `FIRST_ROW` static per panel) instead of through its
  ScrollArea (which can't scroll from code). The window only moves when the
  highlight would leave it, so each panel adds up the heights above its
  list to know how much shows; the wheel moves the highlight. Cleared on
  close. Lists sit in `ui::list_box`, which clips the rows inside its border
  (amane clips at the outer edge, border included), so rows can't cover it.
- `system.rs`: user@host, OS/kernel/uptime, then two cards like the network
  panel: CPU/memory/disk/temperature meters, network speed and battery on
  laptops; and
  under a "Settings" heading the accent swatches, the brightness slider and
  the animations (`a`), night light (`l`), idle (`i`) and eye breaks (`e`,
  with "next in 14 min" beside it) checkboxes (`ui::checkbox`). Buttons for wallpaper
  (`w`), notifications (`n`), session (`s`).
- `calendar.rs`: month + weather as two cards on one grid (see 5.5).
- `wallpaper.rs`: the wallpaper strip along the bottom, with the desktop
  designs as a second card above it (see 5.6).
- `keybinds.rs`: the keybind sheet (`SUPER+/`): a search box over mango's
  binds in three columns (`layout`/`place` spread the sections evenly), the
  config re-read when its mtime changes, plus the keys every panel shares.

**Services and helpers**
- `audio/mod.rs`: `Devices` from `wpctl status`/`inspect` (amane's `Audio`
  only knows the defaults).
- `audio/privacy.rs`: `Privacy`, whether a microphone is recording or the
  screen is shared (a long-running `pw-mon` as the signal, `pw-dump Node` to
  read; see 5.12).
- `audio/streams.rs`: `Streams`, the playback streams (`Stream/Output/Audio`)
  and the audio panel's selection; filled from privacy.rs's `pw-dump Node`
  (no polling of its own), changed through `wpctl set-volume`/`set-mute` on
  one worker thread that sends only the newest change per stream.
- `bluetooth/mod.rs`, `bluetooth/agent.rs`: BlueZ jobs and failures, the
  low-battery notification (`battery_warnings`); the
  pairing agent (exports `org.bluez.Agent1`).
- `network/mod.rs`, `details.rs`, `profiles.rs`: NetworkManager over D-Bus on
  top of amane's `Network` (connect attempts, details, forgetting).
- `vpn/mod.rs`, `tunnels.rs`, `tailscale.rs`: tunnels in `/sys/class/net`,
  `ip route get`, `tailscale status --peers=false`, exit nodes.
- `weather/mod.rs`, `forecast.rs`: Open-Meteo CSV via curl; fetched by the
  calendar (30 min) and the bar's clock (2 h).
- `notifications/mod.rs`, `card.rs`, `history.rs`: shared card, unread
  tracking (`Seen`), `send()` for the shell's own notifications, history.
- `brightness.rs`: brightness over DDC/CI or a laptop backlight (see 5.9).
- `covers.rs`: cover art paths/downloads for "Now playing" (curl, the newest
  `KEEP` = 32 kept in `$XDG_RUNTIME_DIR/pyrrha/covers`).
- `layout.rs`: mango's layout and overview state per monitor (own
  `watch all-monitors` socket).
- `session.rs`: session actions, the `lock` IPC, logind watcher.
- `screenshot.rs`: grim/slurp/wl-copy, notification after capture; annotate
  pipes the capture into satty (configured in `~/.nixos/home/satty.nix`).
- `recording.rs`: `Recording` (seconds recorded, for the bar), wf-recorder
  start/stop (SIGINT), the `record` IPC; picks up a recording still running
  after a restart from `$XDG_RUNTIME_DIR/pyrrha/recording`.
  `frame_view`: an always-mapped, click-through overlay window per monitor
  that frames a recorded region (`RecordedRegion`), just outside it.
- `system.rs`: `SystemInfo` (os, kernel, uptime, disk, temperatures, network
  speed).
- `health.rs`: cpu/gpu temperatures from `/sys/class/hwmon` (`Temperatures`,
  also the system panel's Temp row) and the background health check that
  notifies once per problem (see 5.14).
- `theme.rs`: `Theme` colors, `Accent` service and the `accent` IPC; writes strata's theme (`strata-theme.toml` in the state folder, linked from `~/.config/strata/themes/cendre.toml` by `~/.nixos/home/strata.nix`) and aoide's (`aoide-theme.toml` in the state folder, for `~/.config/aoide/themes/cendre.toml` to link to; it follows the cendre theme in aoide's `contrib/themes`) at launch and on every accent change.
- `animations.rs`: the `Animations` on/off setting (state file
  `animations`), `DURATION` and `follow()` (see 5.11).
- `night_light.rs`: `NightLight` (whether wlsunset.service runs), read and
  switched on threads through `user_unit.rs` (see 5.13).
- `idle.rs`: `Idle` (whether hypridle.service runs), the same shape as
  night light; the system panel's "Idle" switch (see 5.7).
- `user_unit.rs`: `State`, `read_state(unit)` and `switch(unit, wanted)`,
  the `systemctl --user` calls behind both switches. Tests: `user_unit::`.
- `json.rs`: small JSON reader (`parse`, `Value` getters) and `quote()`.
- `command.rs`: `capture(command, timeout)`, a program's output with a time
  limit (kills and waits on timeout), `read` (its output on success),
  `feed(child, input)` (writes stdin, always waits), and curl's limits; used
  for tailscale, ddcutil, wpctl, ip, df, curl and grim, so a hung call can't
  leave a busy flag set. Use it for new external calls.
  `feed(child, input)` writes a piped stdin, closes it and always waits (no
  zombies when the write fails).
- `keybinds.rs`: mango's binds from `~/.config/mango/config.conf` as
  sections of keys and actions in words (`parse`, folding, `matches` for
  the search; see done.md item 23).
- `doctor.rs`: `amane-shell doctor` (main() checks the argument before the
  app starts): what this host is missing, from programs on `$PATH`, `systemctl`,
  `busctl`, `fc-list`, `/dev/i2c-*` and `tailscale debug prefs`, each with the
  feature and a fix; reads the settings for terminal, annotator, recorder,
  units, render node (done.md 50).
- `settings.rs`: the per-machine values (terminal, annotator, recorder, the
  idle and night-light units, the gpu render node, cpu/gpu hwmon drivers, the
  wallpaper/screenshot/screencast folders, the default weather place), compiled
  in: `Settings::default()`, and `src/settings/<hostname>.rs` changing what a
  host needs, picked by `/proc/sys/kernel/hostname`; `settings()` is a plain
  static, safe in views. `config_home()` is also how `keybinds.rs` finds
  mango's config (done.md 49).
- `state.rs`: `path(name)`/`save(name, text)` in the state folder, saved
  through `write_atomically` (temp file + rename, also used by the
  notification history); `runtime_dir()` and `runtime_path(name)` for
  `$XDG_RUNTIME_DIR/pyrrha`.
- `run_history.rs`: the launcher's `>` and `>>` commands, 50 per mode, newest
  first, in the state files `runs` and `terminal-runs`.
- `calendar.rs`, `calculator.rs`, `usage.rs`, `clipboard_preview.rs`, `clock.rs`.

