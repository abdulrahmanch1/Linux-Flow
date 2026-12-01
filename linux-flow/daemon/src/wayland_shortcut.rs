use crate::{error::DaemonError, keys, vk_util, wayland_clipboard::State};
use std::os::fd::AsFd;
use wayland_client::{delegate_noop, protocol::wl_seat, Connection, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1 as manager, zwp_virtual_keyboard_v1 as keyboard,
};

const KEYMAP: &str = concat!(
    r#"xkb_keymap {
    xkb_keycodes "paste" {
        minimum = 8; maximum = 255;
        <LCTL> = 37; <LFSH> = 50; <AB04> = 55;
    };
    xkb_types "paste" { include "complete" };
    xkb_compatibility "paste" { include "complete" };
    xkb_symbols "paste" {
        key <LCTL> { [ Control_L ] };
        key <LFSH> { [ Shift_L ] };
        key <AB04> { [ v, V ] };
        modifier_map Control { <LCTL> };
        modifier_map Shift { <LFSH> };
    };
};
"#,
    "\0"
);

// Core XKB modifier indices in KEYMAP (Shift = 0, Control = 2).
const SHIFT: u32 = 1;
const CONTROL: u32 = 1 << 2;

/// One temporary keyboard for the shortcut, never for the dictated text.
/// Its Latin V is independent of the user's active Arabic/English layout.
pub(super) struct PasteKeyboard {
    conn: Connection,
    keyboard: keyboard::ZwpVirtualKeyboardV1,
}

impl PasteKeyboard {
    pub fn new(
        conn: &Connection,
        manager: &manager::ZwpVirtualKeyboardManagerV1,
        seat: &wl_seat::WlSeat,
        qh: &QueueHandle<State>,
    ) -> Result<Self, DaemonError> {
        let keymap = vk_util::keymap_fd(KEYMAP)?;
        let keyboard = manager.create_virtual_keyboard(seat, qh, ());
        keyboard.keymap(1, keymap.as_fd(), KEYMAP.len() as u32);
        Ok(Self {
            conn: conn.clone(),
            keyboard,
        })
    }

    pub fn press(self, shift: bool) -> Result<(), DaemonError> {
        // COSMIC activates this keyboard's keymap on its first *key* event.
        // A mask sent before that can be reset by the switch, leaving a bare V.
        self.modifier(keys::KEY_LEFTCTRL, true, CONTROL);
        if shift {
            self.modifier(keys::KEY_LEFTSHIFT, true, CONTROL | SHIFT);
        }
        self.key(keys::KEY_V, true);
        self.key(keys::KEY_V, false);
        if shift {
            self.modifier(keys::KEY_LEFTSHIFT, false, CONTROL);
        }
        self.modifier(keys::KEY_LEFTCTRL, false, 0);
        self.keyboard.destroy();
        self.conn
            .flush()
            .map_err(|e| DaemonError::InjectionFailed(format!("paste shortcut: {e}")))
    }

    fn modifier(&self, code: u16, down: bool, depressed: u32) {
        self.key(code, down);
        // Some compositors use the explicit mask rather than deriving it from keys.
        self.keyboard.modifiers(depressed, 0, 0, 0);
    }

    fn key(&self, code: u16, down: bool) {
        self.keyboard
            .key(vk_util::now_ms(), u32::from(code), u32::from(down));
    }
}

delegate_noop!(State: manager::ZwpVirtualKeyboardManagerV1);
delegate_noop!(State: keyboard::ZwpVirtualKeyboardV1);
