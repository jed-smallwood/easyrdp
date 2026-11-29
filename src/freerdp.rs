//! Turning a profile into a FreeRDP session and making sense of how it ended.
//!
//! The client is started as `<client> /args-from:stdin` and every option,
//! including the password, is written to its stdin, so nothing sensitive
//! shows up in the process list.

use std::cell::RefCell;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::rc::Rc;

use gtk::{gio, glib};

use crate::profile::{Audio, CertPolicy, Client, Network, Profile, ScreenMode};

/// The SDL client is native on Wayland and shows certificate and credential
/// prompts in its own dialogs. Its hotkeys use Right Shift (e.g. Right
/// Shift+Enter leaves full screen) and it has no connection bar.
const SDL: &[&str] = &["sdl-freerdp3", "sdl-freerdp"];
/// The X11 client runs through XWayland. It has the mstsc-style connection
/// bar (/floatbar) and Ctrl+Alt hotkeys.
const X11: &[&str] = &["xfreerdp3", "xfreerdp"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sdl,
    X11,
}

impl Kind {
    pub fn leave_fullscreen_keys(self) -> &'static str {
        match self {
            Kind::Sdl => "Right Shift+Enter",
            Kind::X11 => "Ctrl+Alt+Enter",
        }
    }
}

/// Which client a profile will use: an explicit choice, or for Automatic,
/// X11 when the connection bar is wanted (SDL can't show it) and SDL
/// otherwise, falling back to whichever is installed.
pub fn resolve_client(p: &Profile) -> Result<(PathBuf, Kind), String> {
    let wants_bar = p.connection_bar && p.screen != ScreenMode::Window;
    let order: &[Kind] = match p.client {
        Client::Sdl => &[Kind::Sdl],
        Client::X11 => &[Kind::X11],
        Client::Auto if wants_bar => &[Kind::X11, Kind::Sdl],
        Client::Auto => &[Kind::Sdl, Kind::X11],
    };
    order
        .iter()
        .find_map(|&kind| {
            let names = if kind == Kind::Sdl { SDL } else { X11 };
            names.iter().find_map(glib::find_program_in_path).map(|path| (path, kind))
        })
        .ok_or_else(|| match p.client {
            Client::X11 => "The X11 FreeRDP client isn't installed. Install it with “sudo apt install freerdp3-x11”.".into(),
            Client::Sdl => "The SDL FreeRDP client isn't installed. Install it with “sudo apt install freerdp3-sdl”.".into(),
            Client::Auto => "FreeRDP isn't installed. Install it with “sudo apt install freerdp3-sdl freerdp3-x11”.".into(),
        })
}

/// Builds the FreeRDP arguments for the given client. `auto_size` is used
/// for windowed sessions that don't specify a size.
pub fn build_args(
    p: &Profile,
    kind: Kind,
    password: Option<&str>,
    auto_size: (u32, u32),
) -> Result<Vec<String>, String> {
    let mut args = vec![format!("/v:{}", p.host.trim()), format!("/t:{}", p.name)];

    if !p.username.is_empty() {
        args.push(format!("/u:{}", p.username));
    }
    if !p.domain.is_empty() {
        args.push(format!("/d:{}", p.domain));
    }
    if let Some(pw) = password {
        args.push(format!("/p:{pw}"));
    }

    match p.screen {
        ScreenMode::Window => {
            let (w, h) = p.size.unwrap_or(auto_size);
            args.push(format!("/size:{w}x{h}"));
        }
        ScreenMode::Fullscreen => args.push("/f".into()),
        ScreenMode::AllMonitors => {
            args.push("/f".into());
            args.push("/multimon".into());
        }
    }
    // SDL sends its multi-monitor layout through the resize channel too early
    // after a GNOME Remote Desktop login handover, and the server ends the
    // session ("monitor layout PDU before ... capabilities"). Without
    // dynamic resolution it doesn't send it.
    let sdl_multimon = kind == Kind::Sdl && p.screen == ScreenMode::AllMonitors;
    if p.dynamic_resolution && !sdl_multimon {
        args.push("+dynamic-resolution".into());
    }
    if p.connection_bar && kind == Kind::X11 {
        // Pinned and visible in full screen, like mstsc's connection bar.
        args.push("/floatbar:sticky:on,default:visible,show:fullscreen".into());
    }
    args.push(format!("/bpp:{}", p.color_depth));

    args.push(if p.clipboard { "+clipboard" } else { "-clipboard" }.into());
    args.push(
        match p.audio {
            Audio::Local => "/sound",
            Audio::Remote => "/audio-mode:server",
            Audio::Off => "/audio-mode:none",
        }
        .into(),
    );
    if p.microphone {
        args.push("/microphone".into());
    }
    if p.share_home {
        args.push(format!("/drive:Home,{}", glib::home_dir().display()));
    }
    if p.printers {
        args.push("/printer".into());
    }
    if p.smartcards {
        args.push("/smartcard".into());
    }

    // With no gateway user given, FreeRDP reuses the session credentials.
    if !p.gateway.trim().is_empty() {
        args.push(format!("/gateway:g:{}", p.gateway.trim()));
    }
    args.push(
        match p.network {
            Network::Auto => "/network:auto",
            Network::Lan => "/network:lan",
            Network::Broadband => "/network:broadband",
            Network::Modem => "/network:modem",
        }
        .into(),
    );
    match p.certificates {
        // xfreerdp asks on the terminal, which a desktop launch doesn't have.
        // Trust-on-first-use still refuses a certificate that has changed.
        CertPolicy::Ask if kind == Kind::X11 => args.push("/cert:tofu".into()),
        CertPolicy::Ask => {}
        CertPolicy::TrustFirstUse => args.push("/cert:tofu".into()),
        CertPolicy::Ignore => args.push("/cert:ignore".into()),
    }
    args.push("+auto-reconnect".into());

    let extra = shlex::split(&p.extra_args)
        .ok_or_else(|| "The extra FreeRDP arguments have an unmatched quote.".to_string())?;
    args.extend(extra);

    if let Some(bad) = args.iter().find(|a| a.contains('\n')) {
        let shown = if bad.starts_with("/p:") { "The password" } else { bad.as_str() };
        return Err(format!("{shown} can't contain a line break."));
    }
    Ok(args)
}

/// How a session ended, in terms the UI can act on.
#[derive(Debug)]
pub enum Ending {
    /// Closed normally; nothing to say.
    Normal,
    /// Ended for an ordinary reason worth mentioning in a toast.
    Notice(String),
    Error {
        title: String,
        message: String,
        /// The credentials were rejected; offer to re-enter the password.
        auth: bool,
        log: String,
    },
}

fn error(title: &str, message: String, auth: bool, log: &str) -> Ending {
    // Keep the end of the log, which is where the reason is.
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines[lines.len().saturating_sub(40)..].join("\n");
    Ending::Error { title: title.into(), message, auth, log: tail }
}

/// How the FreeRDP process ended.
#[derive(Clone, Copy, Debug)]
pub enum Exit {
    Code(i32),
    /// Killed by a signal we didn't send, i.e. it crashed or was killed.
    Signal(i32),
    /// We stopped it (Disconnect).
    Stopped,
}

fn signal_name(sig: i32) -> String {
    match sig {
        4 => "SIGILL".into(),
        6 => "SIGABRT".into(),
        7 => "SIGBUS".into(),
        8 => "SIGFPE".into(),
        9 => "SIGKILL".into(),
        11 => "SIGSEGV".into(),
        13 => "SIGPIPE".into(),
        15 => "SIGTERM".into(),
        n => format!("signal {n}"),
    }
}

/// Maps FreeRDP's exit status (codes are shared by the SDL and X11
/// clients) to an Ending.
pub fn classify(exit: Exit, log: &str, host: &str) -> Ending {
    let code = match exit {
        Exit::Code(code) => code,
        Exit::Stopped => return Ending::Normal,
        Exit::Signal(sig) => {
            return error(
                "FreeRDP Crashed",
                format!("The FreeRDP client stopped unexpectedly ({}).", signal_name(sig)),
                false,
                log,
            );
        }
    };
    let auth_in_log = ["ERRCONNECT_LOGON_FAILURE", "ERRCONNECT_WRONG_PASSWORD", "ERRCONNECT_AUTHENTICATION_FAILED", "STATUS_LOGON_FAILURE"]
        .iter()
        .any(|m| log.contains(m));

    let notice = |s: &str| Ending::Notice(s.to_string());
    match code {
        0 | 11 | 145 => Ending::Normal,
        1 => notice("The remote computer ended the session"),
        2 => notice("Signed out of the remote computer"),
        3 => notice("Disconnected after being idle"),
        4 => notice("Disconnected: sign-in took too long"),
        5 => notice("Disconnected: the session was opened from somewhere else"),
        7 => error("Connection Refused", format!("{host} didn't allow the connection."), false, log),
        9 | 144 => error("Access Denied", "This account doesn't have permission to sign in remotely.".into(), false, log),
        10 => error("Sign-in Required", "The remote computer asked for your password again.".into(), true, log),
        132 | 134 | 154 | 159 => error("Sign-in Failed", "The username or password is incorrect.".into(), true, log),
        135 => error("Account Locked", "This account has been locked out.".into(), false, log),
        151 => error("Account Disabled", "This account has been disabled.".into(), false, log),
        157 => error("Account Expired", "This account has expired.".into(), false, log),
        148 | 149 | 152 => error("Password Expired", "The password has expired and must be changed before signing in.".into(), false, log),
        155 | 156 | 158 => error("Access Denied", "This account isn't allowed to sign in to this computer.".into(), false, log),
        150 => error("Couldn't Sign In", "The Kerberos server couldn't be reached.".into(), false, log),
        139 | 140 => error("Computer Not Found", format!("Couldn't find a computer named “{host}”. Check the name and your network connection."), false, log),
        131 | 141 | 147 => error(
            "Couldn't Connect",
            format!("{host} didn't respond. Make sure it's turned on, Remote Desktop is enabled, and the address is correct."),
            false,
            log,
        ),
        143 => error("Secure Connection Failed", format!("Couldn't set up an encrypted connection to {host}."), false, log),
        _ if auth_in_log => error("Sign-in Failed", "The username or password is incorrect.".into(), true, log),
        _ => error("Connection Failed", format!("FreeRDP stopped with exit code {code}."), false, log),
    }
}

/// Where the output of the last session for a connection is kept.
pub fn log_path(name: &str) -> PathBuf {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || "-_. ".contains(c) { c } else { '_' })
        .collect();
    glib::user_cache_dir()
        .join("frontdesk")
        .join(format!("{}.log", safe.trim_start_matches('.')))
}

fn save_log(name: &str, client: &std::path::Path, args: &[String], exit: Exit, log: &str) {
    let path = log_path(name);
    let shown: Vec<&str> = args
        .iter()
        .map(|a| if a.starts_with("/p:") { "/p:********" } else { a.as_str() })
        .collect();
    let text = format!(
        "client: {}\narguments: {}\nexit: {exit:?}\n\n{log}",
        client.display(),
        shown.join(" ")
    );
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, text) {
        eprintln!("couldn't write {}: {e}", path.display());
    }
}

/// A running FreeRDP session.
#[derive(Clone)]
pub struct Session {
    process: gio::Subprocess,
    stopping: Rc<std::cell::Cell<bool>>,
}

impl Session {
    pub fn start(
        name: &str,
        client: PathBuf,
        args: &[String],
        host: String,
        on_end: impl FnOnce(Ending) + 'static,
    ) -> Result<Session, String> {
        let argv = [client.as_os_str(), OsStr::new("/args-from:stdin")];
        let process = gio::Subprocess::newv(
            &argv,
            gio::SubprocessFlags::STDIN_PIPE
                | gio::SubprocessFlags::STDOUT_PIPE
                | gio::SubprocessFlags::STDERR_MERGE,
        )
        .map_err(|e| format!("Couldn't start FreeRDP: {e}"))?;

        let input = glib::Bytes::from_owned(args.join("\n") + "\n");
        let on_end = Rc::new(RefCell::new(Some(on_end)));
        let stopping = Rc::new(std::cell::Cell::new(false));
        let (proc, stopped, name, args) = (process.clone(), stopping.clone(), name.to_string(), args.to_vec());
        process.communicate_async(Some(&input), gio::Cancellable::NONE, move |result| {
            let log = match &result {
                Ok((Some(out), _)) => String::from_utf8_lossy(out).into_owned(),
                _ => String::new(),
            };
            let exit = if proc.has_exited() {
                Exit::Code(proc.exit_status())
            } else if stopped.get() {
                Exit::Stopped
            } else {
                Exit::Signal(proc.term_sig())
            };
            save_log(&name, &client, &args, exit, &log);
            if let Some(f) = on_end.borrow_mut().take() {
                f(classify(exit, &log, &host));
            }
        });
        Ok(Session { process, stopping })
    }

    pub fn disconnect(&self) {
        self.stopping.set(true);
        self.process.send_signal(15);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_arguments() {
        let p = Profile {
            name: "Work".into(),
            host: "pc:3390".into(),
            username: "alice".into(),
            domain: "CORP".into(),
            share_home: true,
            extra_args: "/gfx:AVC444 '/kbd:layout:0x409'".into(),
            ..Default::default()
        };
        let args = build_args(&p, Kind::Sdl, Some("p,w"), (1600, 900)).unwrap();
        for expected in ["/v:pc:3390", "/u:alice", "/d:CORP", "/p:p,w", "/size:1600x900", "/gfx:AVC444", "/kbd:layout:0x409"] {
            assert!(args.iter().any(|a| a == expected), "missing {expected} in {args:?}");
        }
        assert!(build_args(&Profile { extra_args: "'oops".into(), ..p.clone() }, Kind::Sdl, None, (1, 1)).is_err());
        assert!(build_args(&p, Kind::Sdl, Some("a\nb"), (1, 1)).is_err());
    }

    #[test]
    fn adapts_to_client() {
        let p = Profile { host: "h".into(), screen: ScreenMode::AllMonitors, ..Default::default() };
        let sdl = build_args(&p, Kind::Sdl, None, (1, 1)).unwrap();
        assert!(!sdl.iter().any(|a| a == "+dynamic-resolution"));
        assert!(!sdl.iter().any(|a| a.starts_with("/floatbar")));
        let x11 = build_args(&p, Kind::X11, None, (1, 1)).unwrap();
        assert!(x11.iter().any(|a| a == "+dynamic-resolution"));
        assert!(x11.iter().any(|a| a.starts_with("/floatbar")));
        assert!(x11.iter().any(|a| a == "/cert:tofu"));
    }

    #[test]
    fn classifies_exits() {
        assert!(matches!(classify(Exit::Code(0), "", "h"), Ending::Normal));
        assert!(matches!(classify(Exit::Stopped, "", "h"), Ending::Normal));
        assert!(matches!(classify(Exit::Signal(11), "", "h"), Ending::Error { .. }));
        assert!(matches!(classify(Exit::Code(134), "", "h"), Ending::Error { auth: true, .. }));
        assert!(matches!(classify(Exit::Code(140), "", "h"), Ending::Error { auth: false, .. }));
        assert!(matches!(classify(Exit::Code(200), "ERRCONNECT_LOGON_FAILURE", "h"), Ending::Error { auth: true, .. }));
    }
}
