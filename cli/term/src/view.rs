//! The full-screen view: the screens together, for the night on call. It works at 80 × 24, by keyboard only: 1 to 5
//! or ←→ for the screens, ↑↓ to choose a row, Enter to open or close it, r to read again, ? for the keys, q to quit.
//! A chosen row is marked by reverse video and [brackets], not by colour.

use std::collections::HashSet;
use std::io::{self, Write as _};

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::{cursor, execute, terminal};

use crate::format::Clock;
use crate::text::{Line, RowPart, Span, start};
use crate::theme::{Rgb, Role, Theme};

pub const SCREENS: [&str; 5] = ["Cost now", "What changed", "Connections", "Savings", "Waste"];

/// How many of them are read before the view opens.
const AT_START: usize = 3;

/// What one screen holds now.
#[derive(Debug, Default)]
pub struct Screen {
    pub lines: Vec<Line>,
    pub selected: usize,
    pub closed: HashSet<usize>,
    pub offset: usize,
}

impl Screen {
    fn rows(&self) -> usize {
        self.lines
            .iter()
            .filter_map(|l| match l.row {
                Some(RowPart::Head(n)) => Some(n + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    /// The lines shown: a closed row's details are left out. Each with whether it is the chosen row's head.
    pub fn visible(&self) -> Vec<(&Line, bool)> {
        self.lines
            .iter()
            .filter(|l| !matches!(l.row, Some(RowPart::Detail(n)) if self.closed.contains(&n)))
            .map(|l| (l, l.row == Some(RowPart::Head(self.selected))))
            .collect()
    }

    fn toggle(&mut self) {
        if !self.closed.remove(&self.selected) {
            self.closed.insert(self.selected);
        }
    }
}

/// The view's state, apart from the terminal: the keys change it, [`frame`] draws it.
pub struct App {
    pub current: usize,
    pub screens: [Screen; SCREENS.len()],
    pub help: bool,
    pub quit: bool,
}

/// What a key asks the caller for.
#[derive(Debug, PartialEq, Eq)]
pub enum Ask {
    Nothing,
    /// Read the current screen again.
    Reload,
}

impl App {
    pub fn new() -> Self {
        App {
            current: 0,
            screens: Default::default(),
            help: false,
            quit: false,
        }
    }

    pub fn key(&mut self, k: KeyEvent) -> Ask {
        if k.kind == KeyEventKind::Release {
            return Ask::Nothing;
        }
        if self.help && !matches!(k.code, KeyCode::Char('q')) {
            self.help = false;
            return Ask::Nothing;
        }
        let s = &mut self.screens[self.current];
        match k.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => self.quit = true,
            KeyCode::Char(c @ '1'..='5') => self.current = (c as usize) - ('1' as usize),
            KeyCode::Right | KeyCode::Tab => self.current = (self.current + 1) % SCREENS.len(),
            KeyCode::Left | KeyCode::BackTab => self.current = (self.current + SCREENS.len() - 1) % SCREENS.len(),
            KeyCode::Down | KeyCode::Char('j') => {
                if s.selected + 1 < s.rows() {
                    s.selected += 1;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => s.selected = s.selected.saturating_sub(1),
            KeyCode::Enter | KeyCode::Char(' ') => s.toggle(),
            KeyCode::Char('r') => return Ask::Reload,
            KeyCode::Char('?') => self.help = true,
            _ => {}
        }
        Ask::Nothing
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

fn bg_code(theme: Theme) -> Option<String> {
    match theme {
        Theme::Truecolor(p) if p.paints_background => {
            let Rgb(r, g, b) = p.background;
            Some(format!("\x1b[48;2;{r};{g};{b}m"))
        }
        _ => None,
    }
}

/// A line for the view, `width` wide: the background painted to the edge, the chosen row reversed and its name in
/// brackets.
pub fn paint_row(line: &Line, theme: Theme, chosen: bool, width: usize) -> String {
    let bg = bg_code(theme).unwrap_or_default();
    let mut out = bg.clone();
    let mut used = 0;
    let spans: Vec<Span> = line
        .spans
        .iter()
        .map(|s| {
            if chosen && s.key {
                let t = s.text.trim_end();
                let room = s.text.chars().count();
                let mut text = format!("[{t}]");
                let n = text.chars().count();
                if n < room {
                    text.push_str(&" ".repeat(room - n));
                }
                Span { text, ..s.clone() }
            } else {
                s.clone()
            }
        })
        .collect();
    for s in &spans {
        let left = width.saturating_sub(used);
        if left == 0 {
            break;
        }
        let text: String = s.text.chars().take(left).collect();
        used += text.chars().count();
        let st = start(theme, s.role, s.bold, chosen);
        if st.is_empty() {
            out.push_str(&text);
        } else {
            out.push_str(&st);
            out.push_str(&text);
            out.push_str("\x1b[0m");
            out.push_str(&bg);
        }
    }
    out.push_str(&" ".repeat(width.saturating_sub(used)));
    out.push_str("\x1b[0m");
    out
}

/// The header: the screens' names, the current one in [brackets], and the time. Where they do not fit, as at
/// 80 columns, qloudpulse's own name goes.
pub fn header(current: usize, now: &str, width: usize) -> Line {
    let names: usize = SCREENS.iter().map(|n| n.chars().count() + 5).sum();
    let mut l = Line::new();
    if "qloudpulse  ".len() + names + now.chars().count() <= width {
        l = l.bold("qloudpulse").ink("  ");
    }
    for (i, name) in SCREENS.iter().enumerate() {
        if i == current {
            l = l.push(format!("[{} {name}]", i + 1), Role::Ink, true);
        } else {
            l = l.ink2(format!(" {} {name} ", i + 1));
        }
        l = l.ink(" ");
    }
    let gap = width.saturating_sub(l.width() + now.chars().count());
    l.ink(" ".repeat(gap)).ink2(now)
}

pub const KEYS: [(&str, &str); 7] = [
    ("1 to 5", "a screen"),
    ("← →", "the next screen"),
    ("↑ ↓", "choose a row"),
    ("Enter", "open or close the row"),
    ("r", "read again"),
    ("?", "these keys"),
    ("q", "quit"),
];

/// The whole frame, `width` × `height`, as lines of escape codes and text.
pub fn frame(app: &mut App, theme: Theme, now: &str, width: usize, height: usize) -> Vec<String> {
    let body_h = height.saturating_sub(4).max(1);
    let rule = Line::new().ink2("─".repeat(width));
    let mut out = vec![
        paint_row(&header(app.current, now, width), theme, false, width),
        paint_row(&rule, theme, false, width),
    ];

    let body: Vec<String> = if app.help {
        let mut b = vec![Line::new().bold("Keys"), Line::blank()];
        for (k, what) in KEYS {
            b.push(Line::new().bold(format!("{k:<8}")).ink(what));
        }
        b.push(Line::blank());
        b.push(Line::new().ink2("Any key goes back."));
        b.iter().map(|l| paint_row(l, theme, false, width)).collect()
    } else {
        let s = &mut app.screens[app.current];
        let (rows, selected) = (s.rows(), s.selected);
        let visible = s.visible();
        let chosen_at = visible.iter().position(|(_, c)| *c).unwrap_or(0);
        // Keep the chosen row in sight, with its open details where they fit.
        let mut offset = s.offset;
        if chosen_at < offset {
            offset = chosen_at.saturating_sub(1);
        }
        if chosen_at >= offset + body_h {
            offset = chosen_at + 1 - body_h;
        }
        let max_offset = visible.len().saturating_sub(body_h);
        // At the last row, what is written under the rows comes into sight too.
        if rows > 0 && selected + 1 == rows && chosen_at >= max_offset {
            offset = max_offset;
        }
        offset = offset.min(max_offset);
        let lines: Vec<String> = visible
            .iter()
            .skip(offset)
            .take(body_h)
            .map(|(l, c)| paint_row(l, theme, *c, width))
            .collect();
        s.offset = offset;
        lines
    };
    let blank = paint_row(&Line::blank(), theme, false, width);
    for i in 0..body_h {
        out.push(body.get(i).cloned().unwrap_or_else(|| blank.clone()));
    }
    out.push(paint_row(&rule, theme, false, width));
    let footer = Line::new().ink("1-5 screen  ←→ next  ↑↓ row  ⏎ open  r refresh  ? keys  q quit");
    out.push(paint_row(&footer, theme, false, width));
    out
}

/// Restores the terminal however the view ends.
struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), cursor::Show, terminal::LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

/// Runs the view until q. `load(i, wide)` gives screen `i`'s lines, read again on r.
pub fn run(theme: Theme, clock: &Clock, mut load: impl FnMut(usize, bool) -> Vec<Line>) -> Result<()> {
    let mut app = App::new();
    let (w, _) = terminal::size()?;
    let mut wide = w >= 120;
    // The first screens are read at once: a failed connection sets the exit code. The others when first opened.
    let mut read = [false; SCREENS.len()];
    for (i, s) in app.screens.iter_mut().enumerate() {
        read[i] = i < AT_START;
        s.lines = if read[i] {
            load(i, wide)
        } else {
            vec![Line::new().ink2("Reading...")]
        };
    }
    terminal::enable_raw_mode()?;
    let _guard = Guard;
    let mut stdout = io::stdout();
    execute!(stdout, terminal::EnterAlternateScreen, cursor::Hide)?;
    loop {
        let (w, h) = terminal::size()?;
        let (w, h) = (w as usize, h as usize);
        if (w >= 120) != wide {
            wide = w >= 120;
            for (i, s) in app.screens.iter_mut().enumerate().filter(|(i, _)| read[*i]) {
                s.lines = load(i, wide);
            }
        }
        let now = clock.time(jiff::Timestamp::now());
        let rows = frame(&mut app, theme, &now, w, h);
        let mut buf = String::from("\x1b[H");
        for (i, r) in rows.iter().enumerate() {
            buf.push_str(r);
            if i + 1 < rows.len() {
                buf.push_str("\r\n");
            }
        }
        stdout.write_all(buf.as_bytes())?;
        stdout.flush()?;
        if !read[app.current] {
            read[app.current] = true;
            app.screens[app.current].lines = load(app.current, wide);
            continue;
        }
        match event::read()? {
            Event::Key(k) => {
                if app.key(k) == Ask::Reload {
                    let i = app.current;
                    app.screens[i].lines = load(i, wide);
                }
            }
            Event::Resize(..) => {
                execute!(stdout, terminal::Clear(terminal::ClearType::All))?;
            }
            _ => {}
        }
        if app.quit {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::{self, Opts};
    use crate::{demo, theme};

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    fn app() -> App {
        let o = Opts::default();
        let mut a = App::new();
        a.screens[0].lines = screens::cost(&demo::cost(), &o);
        a.screens[1].lines = screens::changes(&demo::changes(), &o, false);
        a.screens[2].lines = screens::connections(&demo::connections(), &o);
        a.screens[3].lines = screens::savings(&demo::savings(), &o, false);
        a.screens[4].lines = screens::waste(&demo::waste(), &o, false);
        a
    }

    fn strip(s: &str) -> String {
        let mut out = String::new();
        let mut esc = false;
        for c in s.chars() {
            match (esc, c) {
                (false, '\x1b') => esc = true,
                (true, 'm') => esc = false,
                (true, _) => {}
                (false, c) => out.push(c),
            }
        }
        out
    }

    #[test]
    fn keys_move_between_screens_and_rows() {
        let mut a = app();
        a.key(key(KeyCode::Char('3')));
        assert_eq!(a.current, 2);
        a.key(key(KeyCode::Char('5')));
        a.key(key(KeyCode::Right));
        assert_eq!(a.current, 0);
        a.key(key(KeyCode::Left));
        assert_eq!(a.current, 4);
        a.key(key(KeyCode::Char('3')));
        a.key(key(KeyCode::Down));
        a.key(key(KeyCode::Down));
        a.key(key(KeyCode::Down));
        a.key(key(KeyCode::Down));
        assert_eq!(a.screens[2].selected, 3, "stops at the last row");
        a.key(key(KeyCode::Enter));
        assert!(a.screens[2].closed.contains(&3));
        assert_eq!(a.key(key(KeyCode::Char('r'))), Ask::Reload);
        a.key(key(KeyCode::Char('q')));
        assert!(a.quit);
    }

    #[test]
    fn the_frame_fits_80_by_24_and_marks_the_chosen_row() {
        let mut a = app();
        let rows = frame(&mut a, Theme::None, "14:02 UTC", 80, 24);
        assert_eq!(rows.len(), 24);
        let text: Vec<String> = rows.iter().map(|r| strip(r)).collect();
        for t in &text {
            assert_eq!(t.chars().count(), 80, "{t:?}");
        }
        assert!(
            text[0].starts_with("[1 Cost now]  2 What changed   3 Connections   4 Savings   5 Waste"),
            "{}",
            text[0]
        );
        assert!(text[0].trim_end().ends_with("14:02 UTC"));
        assert!(text.iter().any(|t| t.contains("■ [AWS]")), "{text:#?}");
        assert!(text[23].starts_with("1-5 screen"));
    }

    #[test]
    fn the_last_row_brings_the_end_into_sight() {
        for i in [3, 4] {
            let mut a = app();
            a.current = i;
            let draw = |a: &mut App| -> String {
                frame(a, Theme::None, "", 80, 20)
                    .iter()
                    .map(|r| strip(r) + "\n")
                    .collect()
            };
            assert!(draw(&mut a).contains("worked out 19 Dec"));
            for _ in 0..9 {
                a.key(key(KeyCode::Down));
            }
            assert!(draw(&mut a).contains("at list price"), "{}", draw(&mut a));
        }
        let wide = header(0, "14:02 UTC", 120).plain();
        assert!(wide.starts_with("qloudpulse  [1 Cost now]"), "{wide}");
    }

    #[test]
    fn closing_a_row_hides_its_details() {
        let mut a = app();
        a.current = 2;
        let before = a.screens[2].visible().len();
        a.key(key(KeyCode::Enter));
        let after = a.screens[2].visible().len();
        assert!(after < before);
        let text: String = frame(&mut a, Theme::None, "", 80, 24)
            .iter()
            .map(|r| strip(r) + "\n")
            .collect();
        assert!(!text.contains("The API key was revoked"));
    }

    #[test]
    fn nord_paints_its_background_to_the_edge() {
        let row = paint_row(&Line::text("hi"), Theme::Truecolor(theme::NORD), false, 10);
        assert!(row.starts_with("\x1b[48;2;46;52;64m"));
        assert_eq!(strip(&row), "hi        ");
    }

    #[test]
    fn help_lists_the_keys() {
        let mut a = app();
        a.key(key(KeyCode::Char('?')));
        let text: String = frame(&mut a, Theme::None, "", 80, 24)
            .iter()
            .map(|r| strip(r) + "\n")
            .collect();
        assert!(text.contains("Enter   open or close the row"));
        a.key(key(KeyCode::Char('x')));
        assert!(!a.help);
    }
}
