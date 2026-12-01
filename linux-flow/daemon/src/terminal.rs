/// Match application identities (Wayland app ID or X11 resource class), never titles.
pub(super) fn is_terminal(app_id: &str) -> bool {
    let name = app_id.rsplit('.').next().unwrap_or(app_id);
    [
        "ptyxis",
        "cosmic-term",
        "CosmicTerm",
        "gnome-terminal",
        "Terminal",
        "Console",
        "kgx",
        "konsole",
        "kitty",
        "Alacritty",
        "wezterm",
        "foot",
        "footclient",
        "xterm",
        "UXTerm",
        "URxvt",
        "st",
        "st-256color",
        "xfce4-terminal",
        "mate-terminal",
        "terminator",
        "terminology",
        "tilix",
        "guake",
        "tilda",
        "yakuake",
        "BlackBox",
    ]
    .iter()
    .any(|terminal| name.eq_ignore_ascii_case(terminal))
}

#[cfg(test)]
mod tests {
    use super::is_terminal;

    #[test]
    fn recognizes_native_and_flatpak_terminal_ids() {
        for app_id in [
            "app.devsuite.Ptyxis",
            "org.gnome.Ptyxis",
            "com.system76.CosmicTerm",
            "org.gnome.Terminal",
            "org.kde.konsole",
            "Alacritty",
            "net.kovidgoyal.kitty",
            "St-256color",
        ] {
            assert!(is_terminal(app_id), "{app_id}");
        }
    }

    #[test]
    fn does_not_use_terminal_shortcuts_for_editors_or_similar_names() {
        for app_id in [
            "firefox",
            "org.mozilla.firefox",
            "signal",
            "antigravity",
            "code",
            "org.example.TerminalNotes",
            "not-a-terminal",
            "",
        ] {
            assert!(!is_terminal(app_id), "{app_id}");
        }
    }
}
