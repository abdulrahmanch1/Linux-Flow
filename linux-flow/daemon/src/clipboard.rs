use crate::{error::DaemonError, server::KeyInjector};
use linux_flow_shared::display::{detect, DisplayServer};
use std::{
    io::Write,
    process::{Command, Stdio},
    sync::Mutex,
};

#[derive(Default)]
pub(super) struct ClipboardInjector {
    serial: Mutex<()>,
}

impl KeyInjector for ClipboardInjector {
    fn inject_text(&self, text: &str, _: Option<u64>) -> Result<(), DaemonError> {
        if text.is_empty() {
            return Ok(());
        }
        let shortcut = match std::env::var("LINUX_FLOW_PASTE_SHORTCUT").as_deref() {
            Ok("ctrl-shift-v") => Some(true),
            Ok("ctrl-v") => Some(false),
            Ok("auto") | Err(std::env::VarError::NotPresent) => None,
            _ => {
                return Err(DaemonError::InjectionFailed(
                    "LINUX_FLOW_PASTE_SHORTCUT must be auto, ctrl-v or ctrl-shift-v".into(),
                ));
            }
        };
        // Keep setting the selection and sending its shortcut in the same critical section.
        let _guard = self
            .serial
            .lock()
            .map_err(|_| DaemonError::InjectionFailed("clipboard mutex poisoned".into()))?;
        match detect() {
            DisplayServer::Wayland => crate::wayland_clipboard::paste(text, shortcut),
            DisplayServer::X11 => {
                copy_x11(text)?;
                crate::x11_shortcut::send(shortcut)
            }
            DisplayServer::Unknown => Err(DaemonError::InjectionFailed(
                "clipboard requires a Wayland or X11 session".into(),
            )),
        }
    }
}

fn copy_x11(text: &str) -> Result<(), DaemonError> {
    // Bound clipboard setup below the application's five-second IPC deadline.
    // timeout also kills the process group if xclip gets stuck.
    let mut command = Command::new("/usr/bin/timeout");
    command.args([
        "--kill-after=1s",
        "3s",
        "/usr/bin/xclip",
        "-selection",
        "clipboard",
        "-in",
        "-target",
        "UTF8_STRING",
    ]);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| DaemonError::InjectionFailed(format!("clipboard spawn: {e}")))?;
    let written = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(text.as_bytes()),
        None => Err(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "clipboard stdin unavailable",
        )),
    };
    // Closing stdin above gives xclip EOF. It forks after acquiring the selection;
    // waiting for its parent is the readiness fence.
    let status = child.wait()?;
    written?;
    if !status.success() {
        return Err(DaemonError::InjectionFailed(format!(
            "clipboard setup exited with {status}"
        )));
    }
    Ok(())
}
