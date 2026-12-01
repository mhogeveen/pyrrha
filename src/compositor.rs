/*
 * which compositor the shell runs under, the one place that asks: mango, the
 * one it was made for, or clotho (~/git/clotho), told by CLOTHO_SOCKET
 *
 * clotho also sets MANGO_INSTANCE_SIGNATURE (its socket still speaks mango's
 * protocol), so CLOTHO_SOCKET is checked first. without it everything goes
 * the way it always did: mmsg, mango's socket, mango's config.conf
 *
 * clotho is asked on its own socket, one command line per connection and one
 * json line back (`get state`, `get bindings`), with std's UnixStream, so the
 * shell needs no clotho binary for it; only logout runs `clotho msg`
 */

use std::env;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::command;
use crate::json::{self, Value};

// the socket clotho serves, set for every program it starts
const CLOTHO_SOCKET: &str = "CLOTHO_SOCKET";

/*
 * asks the compositor to quit before the session ends (src/session.rs): mango
 * through mmsg, clotho through its own command line tool
 */
const QUIT_MANGO: &str = "mmsg dispatch quit";
const QUIT_CLOTHO: &str = "clotho msg action quit";

// how much of clotho's reply is read at a time
const READ_CHUNK: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compositor {
    Mango,
    Clotho,
}

impl Compositor {
    /*
     * from the environment, through variable so the tests needn't touch the
     * real one; an empty CLOTHO_SOCKET names no socket, so it counts as unset
     */
    fn from_environment(variable: impl Fn(&str) -> Option<OsString>) -> Self {
        match variable(CLOTHO_SOCKET) {
            Some(socket) if !socket.is_empty() => Compositor::Clotho,
            _ => Compositor::Mango,
        }
    }

    // mango's layouts and overview (src/layout.rs, the bar's [S], the layout panel); clotho has one layout
    pub fn has_layouts(self) -> bool {
        self == Compositor::Mango
    }

    // the command that makes the compositor quit, for the logout line
    pub fn quit_command(self) -> &'static str {
        match self {
            Compositor::Mango => QUIT_MANGO,
            Compositor::Clotho => QUIT_CLOTHO,
        }
    }
}

// the compositor this shell runs under; the environment doesn't change while it runs
pub fn current() -> Compositor {
    static CURRENT: OnceLock<Compositor> = OnceLock::new();

    *CURRENT.get_or_init(|| Compositor::from_environment(|name| env::var_os(name)))
}

/*
 * every monitor as mango's `get all-monitors` gives it, {"monitors":[...]} with
 * each one's name, x, y, width and height (logical), scale and whether it has
 * focus ("active"); None when the compositor doesn't answer in time
 */
pub fn monitors(timeout: Duration) -> Option<Value> {
    match current() {
        Compositor::Mango => {
            command::read(Command::new("mmsg").args(["get", "all-monitors"]), timeout)
                .and_then(|answer| json::parse(&answer))
        }
        Compositor::Clotho => clotho("get state", timeout)
            .and_then(|answer| json::parse(&answer))
            .and_then(|state| monitors_from_state(&state)),
    }
}

// clotho's `get bindings` reply, one json line; None when clotho doesn't answer in time
pub fn clotho_bindings(timeout: Duration) -> Option<String> {
    clotho("get bindings", timeout)
}

/*
 * clotho's outputs in mango's shape, so what reads mango's monitors reads
 * them too: the same logical sizes and fractional scale, "focused" as mango's
 * "active". None without an outputs list, like an error reply
 */
fn monitors_from_state(state: &Value) -> Option<Value> {
    let Value::List(outputs) = state.get("outputs") else {
        return None;
    };

    let entry = |name: &str, value: Value| (String::from(name), value);

    let monitors = outputs
        .iter()
        .map(|output| {
            Value::Object(vec![
                entry("name", output.get("name").clone()),
                entry("active", Value::Bool(output.get("focused").bool())),
                entry("x", output.get("x").clone()),
                entry("y", output.get("y").clone()),
                entry("width", output.get("width").clone()),
                entry("height", output.get("height").clone()),
                entry("scale", output.get("scale").clone()),
            ])
        })
        .collect();

    Some(Value::Object(vec![entry(
        "monitors",
        Value::List(monitors),
    )]))
}

/*
 * one command to clotho's socket and the first line of its reply; the whole
 * exchange gets timeout, like a program would, so a stuck clotho can't hold
 * the caller up any longer than a stuck mmsg could
 */
fn clotho(request: &str, timeout: Duration) -> Option<String> {
    let path = env::var_os(CLOTHO_SOCKET)?;

    exchange(UnixStream::connect(path).ok()?, request, timeout)
}

fn exchange(mut stream: UnixStream, request: &str, timeout: Duration) -> Option<String> {
    let deadline = Instant::now() + timeout;

    stream.set_write_timeout(Some(timeout)).ok()?;
    stream.write_all(format!("{request}\n").as_bytes()).ok()?;

    let mut reply = Vec::new();
    let mut chunk = [0; READ_CHUNK];

    while !reply.contains(&b'\n') {
        let left = deadline.saturating_duration_since(Instant::now());

        // a zero read timeout would mean none at all
        if left.is_zero() {
            return None;
        }

        stream.set_read_timeout(Some(left)).ok()?;

        let read = stream.read(&mut chunk).ok()?;

        // clotho closes after its reply, a last line may come without its newline
        if read == 0 {
            break;
        }

        reply.extend_from_slice(&chunk[..read]);
    }

    let reply = String::from_utf8(reply).ok()?;
    let line = reply.lines().next()?.trim();

    (!line.is_empty()).then(|| String::from(line))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(variables: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let variables: Vec<(String, String)> = variables
            .iter()
            .map(|(name, value)| (String::from(*name), String::from(*value)))
            .collect();

        move |name| {
            variables
                .iter()
                .find(|(candidate, _)| candidate == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn clotho_is_told_by_its_own_socket_first() {
        let both = environment(&[
            ("CLOTHO_SOCKET", "/run/user/1000/clotho-1.sock"),
            ("MANGO_INSTANCE_SIGNATURE", "/run/user/1000/clotho-1.sock"),
        ]);

        assert_eq!(Compositor::from_environment(both), Compositor::Clotho);
    }

    #[test]
    fn otherwise_it_is_mango_as_before() {
        let mango = environment(&[("MANGO_INSTANCE_SIGNATURE", "/run/user/1000/mango.sock")]);

        assert_eq!(Compositor::from_environment(mango), Compositor::Mango);
        assert_eq!(
            Compositor::from_environment(environment(&[])),
            Compositor::Mango
        );
        assert_eq!(
            Compositor::from_environment(environment(&[("CLOTHO_SOCKET", "")])),
            Compositor::Mango
        );
    }

    #[test]
    fn layouts_are_mangos_only() {
        assert!(Compositor::Mango.has_layouts());
        assert!(!Compositor::Clotho.has_layouts());
    }

    #[test]
    fn each_compositor_quits_its_own_way() {
        assert_eq!(Compositor::Mango.quit_command(), "mmsg dispatch quit");
        assert_eq!(Compositor::Clotho.quit_command(), "clotho msg action quit");
    }

    #[test]
    fn clothos_outputs_read_as_mangos_monitors() {
        let state = r#"{"outputs":[{"name":"DP-1","x":0,"y":0,"width":2560,"height":1440,"scale":1.5,"focused":true}],"workspaces":[{"index":1,"output":"DP-1","active":true,"windows":2},{"index":2,"output":"DP-1","active":false,"windows":0}]}"#;

        let monitors = monitors_from_state(&json::parse(state).unwrap()).expect("monitors");

        let list = monitors.get("monitors").list();

        assert_eq!(list.len(), 1);
        assert_eq!(list[0].get("name").text(), "DP-1");
        assert!(list[0].get("active").bool());
        assert_eq!(list[0].get("x").number(), Some(0.0));
        assert_eq!(list[0].get("y").number(), Some(0.0));
        assert_eq!(list[0].get("width").number(), Some(2560.0));
        assert_eq!(list[0].get("height").number(), Some(1440.0));
        assert_eq!(list[0].get("scale").number(), Some(1.5));
    }

    #[test]
    fn no_output_is_no_monitors_and_an_error_is_no_answer() {
        let state =
            r#"{"outputs":[],"workspaces":[{"index":1,"output":null,"active":true,"windows":0}]}"#;

        assert_eq!(
            monitors_from_state(&json::parse(state).unwrap()),
            json::parse(r#"{"monitors":[]}"#)
        );
        assert_eq!(
            monitors_from_state(&json::parse(r#"{"error":"unknown command"}"#).unwrap()),
            None
        );
    }

    #[test]
    fn the_first_line_comes_back_from_the_socket() {
        let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");

        let server = std::thread::spawn(move || {
            let mut request = [0; 64];
            let read = theirs.read(&mut request).expect("a request");

            theirs.write_all(b"{\"ok\":true}\nmore\n").expect("a reply");

            String::from_utf8_lossy(&request[..read]).into_owned()
        });

        let reply = exchange(ours, "action quit", Duration::from_secs(5));

        assert_eq!(server.join().unwrap(), "action quit\n");
        assert_eq!(reply.as_deref(), Some(r#"{"ok":true}"#));
    }

    #[test]
    fn a_silent_socket_runs_out_of_time() {
        let (ours, _theirs) = UnixStream::pair().expect("a socket pair");

        let started = Instant::now();

        assert_eq!(exchange(ours, "get state", Duration::from_millis(50)), None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
