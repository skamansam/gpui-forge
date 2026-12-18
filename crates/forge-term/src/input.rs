//! Input encoding: keystrokes and mouse events → PTY byte sequences.
//!
//! Pure tables, no I/O. The view encodes and hands bytes to a sink. The
//! PTY session writes them to the child. Same job Zed's `mappings/keys.rs`
//! and `mappings/mouse.rs` do — xterm-compatible sequences throughout.

/// Modifier state at key-press time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyMods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeyMods {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
    };

    pub fn any(&self) -> bool {
        self.ctrl || self.alt || self.shift
    }

    /// The xterm modifier parameter: 1 + shift + alt*2 + ctrl*4.
    fn param(&self) -> u8 {
        1 + self.shift as u8 + self.alt as u8 * 2 + self.ctrl as u8 * 4
    }
}

/// A mouse button the terminal can report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseBtn {
    Left,
    Middle,
    Right,
}

impl MouseBtn {
    fn code(self) -> u8 {
        match self {
            Self::Left => 0,
            Self::Middle => 1,
            Self::Right => 2,
        }
    }
}

/// A wheel step direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDir {
    Up,
    Down,
    Left,
    Right,
}

impl WheelDir {
    fn code(self) -> u8 {
        match self {
            Self::Up => 64,
            Self::Down => 65,
            Self::Left => 66,
            Self::Right => 67,
        }
    }
}

/// What the mouse did, for report encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Press(MouseBtn),
    Release(MouseBtn),
    /// Drag or hover. `None` = motion with no button held (code 35).
    Motion(Option<MouseBtn>),
    Wheel(WheelDir),
}

fn csi_final(body: &str, final_byte: char) -> Vec<u8> {
    let mut v = format!("\x1b[{body}").into_bytes();
    v.push(final_byte as u8);
    v
}

/// Encode one keystroke as PTY input bytes.
///
/// `key` is the unmodified key name (`"a"`, `"enter"`, `"f5"`, `"up"`).
/// `key_char` is the character the press produces after layout and shift
/// (`Some("A")` for shift-a) — typed text goes through it. `app_cursor`
/// switches arrow/home/end to DECCKM sequences. Returns `None` for keys
/// with no terminal meaning (bare modifiers, unknown names).
pub fn encode_key(
    key: &str,
    key_char: Option<&str>,
    mods: &KeyMods,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    let m = mods.param();
    let modified = mods.any();
    match key {
        "enter" | "return" => Some(vec![b'\r']),
        "tab" if mods.shift => Some(b"\x1b[Z".to_vec()),
        "tab" => Some(vec![b'\t']),
        "backspace" => Some(vec![0x7f]),
        "escape" | "esc" => Some(vec![0x1b]),
        "space" if mods.ctrl => Some(vec![0x00]),
        "space" if mods.alt => Some(b"\x1b ".to_vec()),
        "space" => Some(b" ".to_vec()),
        "up" | "down" | "right" | "left" => {
            let f = match key {
                "up" => 'A',
                "down" => 'B',
                "right" => 'C',
                _ => 'D',
            };
            if modified {
                Some(csi_final(&format!("1;{m}"), f))
            } else if app_cursor {
                Some(format!("\x1bO{f}").into_bytes())
            } else {
                Some(format!("\x1b[{f}").into_bytes())
            }
        }
        "home" | "end" => {
            let f = if key == "home" { 'H' } else { 'F' };
            if modified {
                Some(csi_final(&format!("1;{m}"), f))
            } else if app_cursor {
                Some(format!("\x1bO{f}").into_bytes())
            } else {
                Some(format!("\x1b[{f}").into_bytes())
            }
        }
        "pageup" | "pagedown" | "insert" | "delete" => {
            let n = match key {
                "insert" => 2,
                "delete" => 3,
                "pageup" => 5,
                _ => 6,
            };
            if modified {
                Some(format!("\x1b[{n};{m}~").into_bytes())
            } else {
                Some(format!("\x1b[{n}~").into_bytes())
            }
        }
        k if k.len() > 1 && k.starts_with('f') && k[1..].parse::<u8>().is_ok() => {
            let n: u8 = k[1..].parse().ok()?;
            match n {
                // F1-F4 use SS3 unmodified, CSI with a modifier.
                1..=4 => {
                    let f = (b'P' + n - 1) as char;
                    if modified {
                        Some(csi_final(&format!("1;{m}"), f))
                    } else {
                        Some(format!("\x1bO{f}").into_bytes())
                    }
                }
                5..=12 => {
                    let code = [15, 17, 18, 19, 20, 21, 23, 24][(n - 5) as usize];
                    if modified {
                        Some(format!("\x1b[{code};{m}~").into_bytes())
                    } else {
                        Some(format!("\x1b[{code}~").into_bytes())
                    }
                }
                _ => None,
            }
        }
        k if k.chars().count() == 1 => {
            let c = k.chars().next()?;
            if mods.ctrl {
                let code = match c.to_ascii_lowercase() {
                    'a'..='z' => c.to_ascii_lowercase() as u8 - b'a' + 1,
                    '@' | '2' => 0x00,
                    '3'..='7' | '[' | '\\' | ']' | '^' | '_' | '-' => match c {
                        '3' | '[' => 0x1b,
                        '4' | '\\' => 0x1c,
                        '5' | ']' => 0x1d,
                        '6' | '^' => 0x1e,
                        '7' | '_' | '-' => 0x1f,
                        _ => return None,
                    },
                    '8' | '?' => 0x7f,
                    ' ' => 0x00,
                    _ => return None,
                };
                Some(vec![code])
            } else {
                let ch = key_char.unwrap_or(k);
                let mut v = Vec::with_capacity(8);
                if mods.alt {
                    v.push(0x1b);
                }
                v.extend_from_slice(ch.as_bytes());
                Some(v)
            }
        }
        _ => None,
    }
}

/// Encode a mouse report. `col`/`row` are 0-based display cells. The wire
/// format is 1-based. `sgr` selects SGR extended encoding (`\x1b[<...M/m`)
/// over the legacy `\x1b[M` triplets, which overflow past column 223.
pub fn encode_mouse(kind: MouseKind, col: u16, row: u16, mods: &KeyMods, sgr: bool) -> Vec<u8> {
    let mod_bits = (mods.shift as u8) * 4 + (mods.alt as u8) * 8 + (mods.ctrl as u8) * 16;
    let (code, release) = match kind {
        MouseKind::Press(b) => (b.code() | mod_bits, false),
        MouseKind::Release(b) => {
            if sgr {
                (b.code() | mod_bits, true)
            } else {
                (3 | mod_bits, true)
            }
        }
        MouseKind::Motion(b) => (b.map(|b| b.code()).unwrap_or(3) | 32 | mod_bits, false),
        MouseKind::Wheel(d) => (d.code() | mod_bits, false),
    };
    let (x, y) = (col + 1, row + 1);
    if sgr {
        let final_byte = if release { 'm' } else { 'M' };
        csi_final(&format!("<{code};{x};{y}"), final_byte)
    } else {
        let mut v = b"\x1b[M".to_vec();
        v.push(code + 32);
        // The legacy format packs coord+32 into one byte — clamp at 223
        // (the protocol's max) so wide grids don't wrap the byte.
        v.push(x.min(223) as u8 + 32);
        v.push(y.min(223) as u8 + 32);
        v
    }
}

/// Paste text into the PTY. `bracketed` wraps it in the `\x1b[200~`/`\x1b[201~`
/// markers — read [`ModeFlags::BRACKETED_PASTE`](crate::snapshot::ModeFlags)
/// before choosing.
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if !bracketed {
        return text.as_bytes().to_vec();
    }
    let mut v = b"\x1b[200~".to_vec();
    v.extend_from_slice(text.as_bytes());
    v.extend_from_slice(b"\x1b[201~");
    v
}

/// A [`gpui::Keystroke`] → [`encode_key`]. `app_cursor` should come from
/// [`ModeFlags::APP_CURSOR`](crate::snapshot::ModeFlags).
#[cfg(feature = "gpui")]
pub fn encode_keystroke(ks: &gpui::Keystroke, app_cursor: bool) -> Option<Vec<u8>> {
    let mods = KeyMods {
        ctrl: ks.modifiers.control,
        alt: ks.modifiers.alt,
        shift: ks.modifiers.shift,
    };
    encode_key(&ks.key, ks.key_char.as_deref(), &mods, app_cursor)
}

/// [`gpui::Modifiers`] → [`KeyMods`].
#[cfg(feature = "gpui")]
pub fn mods_of(m: &gpui::Modifiers) -> KeyMods {
    KeyMods {
        ctrl: m.control,
        alt: m.alt,
        shift: m.shift,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(key: &str, ctrl: bool, alt: bool, shift: bool, app: bool) -> Vec<u8> {
        encode_key(key, None, &KeyMods { ctrl, alt, shift }, app).unwrap_or_default()
    }

    #[test]
    fn plain_letter() {
        assert_eq!(enc("a", false, false, false, false), b"a");
    }

    #[test]
    fn ctrl_c_is_etx() {
        assert_eq!(enc("c", true, false, false, false), vec![0x03]);
    }

    #[test]
    fn alt_prefixes_esc() {
        assert_eq!(enc("x", false, true, false, false), b"\x1bx");
    }

    #[test]
    fn arrows() {
        assert_eq!(enc("up", false, false, false, false), b"\x1b[A");
        assert_eq!(enc("up", false, false, false, true), b"\x1bOA");
        assert_eq!(enc("up", true, false, false, false), b"\x1b[1;5A");
        assert_eq!(enc("left", false, true, true, false), b"\x1b[1;4D");
    }

    #[test]
    fn shift_tab_is_backtab() {
        assert_eq!(enc("tab", false, false, true, false), b"\x1b[Z");
    }

    #[test]
    fn f_keys() {
        assert_eq!(enc("f1", false, false, false, false), b"\x1bOP");
        assert_eq!(enc("f5", false, false, false, false), b"\x1b[15~");
        assert_eq!(enc("f12", true, false, false, false), b"\x1b[24;5~");
    }

    #[test]
    fn sgr_mouse_report() {
        let m = KeyMods::NONE;
        assert_eq!(
            encode_mouse(MouseKind::Press(MouseBtn::Left), 9, 4, &m, true),
            b"\x1b[<0;10;5M"
        );
        assert_eq!(
            encode_mouse(MouseKind::Release(MouseBtn::Left), 9, 4, &m, true),
            b"\x1b[<0;10;5m"
        );
        assert_eq!(
            encode_mouse(MouseKind::Wheel(WheelDir::Down), 0, 0, &m, true),
            b"\x1b[<65;1;1M"
        );
    }

    #[test]
    fn legacy_mouse_report() {
        let m = KeyMods::NONE;
        assert_eq!(
            encode_mouse(MouseKind::Press(MouseBtn::Right), 0, 0, &m, false),
            b"\x1b[M\"!!"
        );
    }

    #[test]
    fn bracketed_paste_wraps() {
        assert_eq!(paste_bytes("hi", true), b"\x1b[200~hi\x1b[201~");
        assert_eq!(paste_bytes("hi", false), b"hi");
    }
}
