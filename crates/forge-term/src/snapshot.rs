//! The shared read model: a point-in-time copy of the grid.
//!
//! `Emulator` (manual byte feed) and `forge_term_pty::Session` (PTY-driven)
//! both produce [`GridSnapshot`]s. Views paint snapshots. Agent-facing
//! callers read text and mode flags from them without touching the
//! emulator's lock — `Session` refreshes its snapshot on every `Wakeup`,
//! the way Zed's `last_content` works.

use std::ops::Range;

use alacritty_terminal::{
    event::EventListener,
    grid::Dimensions,
    index::{Column, Line},
    term::{Term, TermMode},
};

use crate::emulator::{CellSnapshot, CursorShape, CursorSnapshot};

/// Terminal mode flags a caller inspects — subset of alacritty's `TermMode`
/// flattened so consumers never name the upstream type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModeFlags(u32);

impl ModeFlags {
    pub const NONE: Self = Self(0);
    /// Alternate screen buffer active — a fullscreen TUI is running.
    pub const ALT_SCREEN: Self = Self(1 << 0);
    /// Application cursor keys (DECCKM): arrows encode as `\x1bO_` not `\x1b[_`.
    pub const APP_CURSOR: Self = Self(1 << 1);
    /// Application keypad.
    pub const APP_KEYPAD: Self = Self(1 << 2);
    /// Bracketed paste enabled — wrap pasted text in `\x1b[200~`/`\x1b[201~`.
    pub const BRACKETED_PASTE: Self = Self(1 << 3);
    /// Any mouse-reporting mode active — clicks go to the child, not selection.
    pub const MOUSE_REPORT: Self = Self(1 << 4);
    /// SGR extended mouse encoding (vs. the legacy `\x1b[M` byte triplets).
    pub const SGR_MOUSE: Self = Self(1 << 5);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl From<TermMode> for ModeFlags {
    fn from(m: TermMode) -> Self {
        let mut flags = Self::NONE;
        if m.contains(TermMode::ALT_SCREEN) {
            flags.0 |= Self::ALT_SCREEN.0;
        }
        if m.contains(TermMode::APP_CURSOR) {
            flags.0 |= Self::APP_CURSOR.0;
        }
        if m.contains(TermMode::APP_KEYPAD) {
            flags.0 |= Self::APP_KEYPAD.0;
        }
        if m.contains(TermMode::BRACKETED_PASTE) {
            flags.0 |= Self::BRACKETED_PASTE.0;
        }
        if m.intersects(TermMode::MOUSE_MODE) {
            flags.0 |= Self::MOUSE_REPORT.0;
        }
        if m.contains(TermMode::SGR_MOUSE) {
            flags.0 |= Self::SGR_MOUSE.0;
        }
        flags
    }
}

/// A cell position in display coordinates — what a mouse event maps to.
/// `row` counts viewport rows (0 = top). `col` counts columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CellPoint {
    pub row: usize,
    pub col: usize,
}

impl CellPoint {
    pub fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }
}

/// A point-in-time copy of the visible grid plus scroll/mode state.
#[derive(Debug, Clone)]
pub struct GridSnapshot {
    /// Viewport rows, top to bottom, as styled cells.
    pub rows: Vec<Vec<CellSnapshot>>,
    /// Cursor in viewport coordinates. `None` when hidden or scrolled out.
    pub cursor: Option<CursorSnapshot>,
    /// Lines of scrollback currently above the viewport.
    pub display_offset: usize,
    /// Total lines of scrollback retained.
    pub history_lines: usize,
    /// Mode flags at snapshot time.
    pub modes: ModeFlags,
}

impl Default for GridSnapshot {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            cursor: None,
            display_offset: 0,
            history_lines: 0,
            modes: ModeFlags::NONE,
        }
    }
}

impl GridSnapshot {
    /// Viewport as plain text — rows joined by `\n`, trailing blanks trimmed.
    pub fn text(&self) -> String {
        self.rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|c| if c.wide_spacer || c.hidden { ' ' } else { c.ch })
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end_matches('\n')
            .to_string()
    }

    /// Plain text of one viewport row.
    pub fn row_text(&self, row: usize) -> String {
        self.rows
            .get(row)
            .map(|r| {
                r.iter()
                    .map(|c| if c.wide_spacer || c.hidden { ' ' } else { c.ch })
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .unwrap_or_default()
    }

    /// Text between two display-coordinate cells, inclusive of `start`.
    /// `None` when the range is empty or out of bounds.
    pub fn range_text(&self, start: CellPoint, end: CellPoint) -> Option<String> {
        if start > end || start.row >= self.rows.len() || end.row >= self.rows.len() {
            return None;
        }
        let mut out = String::new();
        for (row_ix, cells) in self
            .rows
            .iter()
            .enumerate()
            .take(end.row + 1)
            .skip(start.row)
        {
            let from = if row_ix == start.row { start.col } else { 0 };
            let to = if row_ix == end.row {
                end.col
            } else {
                cells.len().saturating_sub(1)
            };
            if from > to || from >= cells.len() {
                continue;
            }
            let seg: String = cells
                .iter()
                .take(to.min(cells.len() - 1) + 1)
                .skip(from)
                .map(|c| if c.wide_spacer || c.hidden { ' ' } else { c.ch })
                .collect();
            out.push_str(seg.trim_end());
            if row_ix < end.row {
                out.push('\n');
            }
        }
        if out.is_empty() { None } else { Some(out) }
    }
}

/// Snapshot any `Term<L>` — generic over the listener so `Emulator` and
/// `Session` share one code path.
pub fn snapshot_term<L: EventListener>(term: &Term<L>) -> GridSnapshot {
    let offset = term.grid().display_offset();
    let screen = term.screen_lines();
    let grid = term.grid();
    let rows = (0..screen)
        .map(|r| row_snapshot(&grid[Line(r as i32 - offset as i32)], term.columns()))
        .collect();
    GridSnapshot {
        rows,
        cursor: cursor_of(term),
        display_offset: offset,
        history_lines: grid.history_size(),
        modes: ModeFlags::from(*term.mode()),
    }
}

/// Plain text over a range of grid lines. `range` indexes `Line` directly:
/// `0..screen_lines` is the viewport, negatives reach into scrollback.
pub fn term_text<L: EventListener>(term: &Term<L>, range: Range<i32>) -> String {
    let grid = term.grid();
    let mut out = String::new();
    for r in range {
        let row = &grid[Line(r)];
        let line: String = (0..term.columns())
            .map(|c| row[Column(c)].c)
            .collect::<String>()
            .trim_end()
            .to_string();
        out.push_str(&line);
        out.push('\n');
    }
    while out.ends_with('\n') {
        out.pop();
    }
    out
}

/// The cursor in viewport coordinates — `None` when hidden or scrolled out.
/// Shared between `Emulator::cursor` and `snapshot_term`.
pub(crate) fn cursor_of<L: EventListener>(term: &Term<L>) -> Option<CursorSnapshot> {
    use alacritty_terminal::index::Point;
    use alacritty_terminal::vte::ansi::CursorShape as AnsiCursorShape;

    let content = term.renderable_content();
    let shape = match content.cursor.shape {
        AnsiCursorShape::Hidden => return None,
        AnsiCursorShape::Block => CursorShape::Block,
        AnsiCursorShape::HollowBlock => CursorShape::HollowBlock,
        AnsiCursorShape::Beam => CursorShape::Beam,
        AnsiCursorShape::Underline => CursorShape::Underline,
    };
    let Point { line, column } = content.cursor.point;
    let row = line.0 + term.grid().display_offset() as i32;
    if row < 0 || row >= term.screen_lines() as i32 {
        return None;
    }
    Some(CursorSnapshot {
        row: row as usize,
        col: column.0,
        shape,
    })
}

/// One grid row → `CellSnapshot`s. Shared between `Emulator::line` and
/// `snapshot_term` so both see identical flags and colors.
pub(crate) fn row_snapshot(
    row: &alacritty_terminal::grid::Row<alacritty_terminal::term::cell::Cell>,
    cols: usize,
) -> Vec<CellSnapshot> {
    use alacritty_terminal::term::cell::Flags;
    (0..cols)
        .map(|col| {
            let cell = &row[Column(col)];
            CellSnapshot {
                ch: cell.c,
                fg: crate::emulator::map_color(cell.fg),
                bg: crate::emulator::map_color(cell.bg),
                bold: cell.flags.intersects(Flags::BOLD),
                dim: cell.flags.intersects(Flags::DIM),
                italic: cell.flags.intersects(Flags::ITALIC),
                underline: cell.flags.intersects(Flags::ALL_UNDERLINES),
                inverse: cell.flags.intersects(Flags::INVERSE),
                hidden: cell.flags.intersects(Flags::HIDDEN),
                wide: cell.flags.intersects(Flags::WIDE_CHAR),
                wide_spacer: cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER),
            }
        })
        .collect()
}

/// What a view or a caller drives a terminal through. `Emulator` (via
/// `Rc<RefCell<Emulator>>`) and `forge_term_pty::Session` both implement it,
/// so one interactive view works for byte streams and real PTYs.
pub trait TerminalModel {
    /// Point-in-time copy of the grid for painting or reading.
    fn snapshot(&self) -> GridSnapshot;
    /// Scroll the display offset by `delta` lines (positive = into history).
    fn scroll_lines(&self, delta: i32);
    /// Current mode flags — mouse reporting, bracketed paste, alt screen.
    fn modes(&self) -> ModeFlags;
    /// Selected text between two display-coordinate cells.
    fn select_text(&self, start: CellPoint, end: CellPoint) -> Option<String> {
        self.snapshot().range_text(start, end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulator::Emulator;

    #[test]
    fn snapshot_matches_emulator_lines() {
        let mut emu = Emulator::new(10, 3);
        emu.feed(b"\x1b[31mhi\x1b[0m there");
        let snap = emu.snapshot();
        assert_eq!(snap.row_text(0), "hi there");
        assert_eq!(snap.rows[0][0].fg, crate::emulator::CellColor::Indexed(1));
    }

    #[test]
    fn range_text_spans_rows() {
        let mut emu = Emulator::new(10, 3);
        emu.feed(b"abcdef\r\nghijkl");
        let snap = emu.snapshot();
        assert_eq!(
            snap.range_text(CellPoint::new(0, 2), CellPoint::new(1, 3)),
            Some("cdef\nghij".to_string())
        );
    }

    #[test]
    fn modes_reflect_alt_screen() {
        let mut emu = Emulator::new(10, 3);
        emu.feed(b"\x1b[?1049h");
        let snap = emu.snapshot();
        assert!(snap.modes.contains(ModeFlags::ALT_SCREEN));
    }
}
