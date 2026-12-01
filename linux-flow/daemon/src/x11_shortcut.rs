use crate::{error::DaemonError, terminal::is_terminal};
use std::process::Command;

const XDOTOOL: &str = "/usr/bin/xdotool";
const XPROP: &str = "/usr/bin/xprop";

pub(super) fn send(shortcut_override: Option<bool>) -> Result<(), DaemonError> {
    let chord = paste_chord(shortcut_override, focused_terminal)?;
    // A fresh command with no --window sends XTEST events to the current focus.
    // xdotool resolves the keysyms through the X server's keyboard mapping.
    run(XDOTOOL, &["key", "--clearmodifiers", chord])?;
    Ok(())
}

fn paste_chord(
    shortcut_override: Option<bool>,
    detect: impl FnOnce() -> Result<bool, DaemonError>,
) -> Result<&'static str, DaemonError> {
    Ok(if shortcut_override.map_or_else(detect, Ok)? {
        "ctrl+shift+v"
    } else {
        "ctrl+v"
    })
}

fn focused_terminal() -> Result<bool, DaemonError> {
    // Without -f, xdotool resolves a managed client's focused child to its toplevel.
    let focus = run(XDOTOOL, &["getwindowfocus"])?;
    let id = std::str::from_utf8(&focus)
        .ok()
        .map(str::trim)
        .filter(|s| matches!(s.parse::<u32>(), Ok(1..)))
        .ok_or_else(|| DaemonError::InjectionFailed("xdotool returned no focused window".into()))?;
    // ICCCM WM_CLASS contains instance and class. Request only the second
    // field; the instance may be customized even for an ordinary editor.
    let property = run(
        XPROP,
        &[
            "-notype", "-len", "1024", "-id", id, "8s", " = $1\\n", "WM_CLASS",
        ],
    )?;
    Ok(terminal_class(&property))
}

fn terminal_class(property: &[u8]) -> bool {
    std::str::from_utf8(property)
        .ok()
        .and_then(|s| s.trim_end().strip_prefix("WM_CLASS = \""))
        .and_then(|s| s.strip_suffix('"'))
        .is_some_and(is_terminal)
}

fn run(program: &str, args: &[&str]) -> Result<Vec<u8>, DaemonError> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| DaemonError::InjectionFailed(format!("{program}: {e}")))?;
    if !output.status.success() {
        return Err(DaemonError::InjectionFailed(format!(
            "{program} exited with {}",
            output.status
        )));
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_selects_terminal_or_ordinary_paste_from_resource_class() -> Result<(), DaemonError> {
        for (property, expected) in [
            ("WM_CLASS = \"Gnome-terminal\"\n", "ctrl+shift+v"),
            ("WM_CLASS = \"com.system76.CosmicTerm\"\n", "ctrl+shift+v"),
            ("WM_CLASS = \"firefox\"\n", "ctrl+v"),
            ("WM_CLASS = \"Code\"\n", "ctrl+v"),
            ("WM_CLASS:  not found.\n", "ctrl+v"),
        ] {
            let chord = paste_chord(None, || Ok(terminal_class(property.as_bytes())))?;
            assert_eq!(chord, expected, "{property}");
        }
        Ok(())
    }

    #[test]
    fn explicit_chords_work_without_focus_metadata() -> Result<(), DaemonError> {
        for (shift, expected) in [(true, "ctrl+shift+v"), (false, "ctrl+v")] {
            let chord = paste_chord(Some(shift), || {
                Err(DaemonError::InjectionFailed("no focus metadata".into()))
            })?;
            assert_eq!(chord, expected);
        }
        Ok(())
    }
}
