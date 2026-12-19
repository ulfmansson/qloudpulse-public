//! Lines of styled text, written once and shown three ways: coloured at a terminal, plain when piped, and in the
//! full-screen view, where some lines belong to a row that can be chosen, opened and closed.

use crate::theme::{Ansi, Rgb, Role, Theme};

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub role: Role,
    pub bold: bool,
    /// A row's name: the full-screen view puts it in [brackets] when the row is chosen.
    pub key: bool,
}

/// Where a line sits among a screen's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPart {
    /// The line that names row `n`: always shown, chosen with ↑↓.
    Head(usize),
    /// More of row `n`: hidden when the row is closed.
    Detail(usize),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub spans: Vec<Span>,
    pub row: Option<RowPart>,
}

impl Line {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn blank() -> Self {
        Self::default()
    }

    pub fn text(s: impl Into<String>) -> Self {
        Self::new().ink(s)
    }

    pub fn push(mut self, text: impl Into<String>, role: Role, bold: bool) -> Self {
        self.spans.push(Span {
            text: text.into(),
            role,
            bold,
            key: false,
        });
        self
    }

    pub fn ink(self, text: impl Into<String>) -> Self {
        self.push(text, Role::Ink, false)
    }

    pub fn ink2(self, text: impl Into<String>) -> Self {
        self.push(text, Role::Ink2, false)
    }

    pub fn bold(self, text: impl Into<String>) -> Self {
        self.push(text, Role::Ink, true)
    }

    pub fn role(self, role: Role, text: impl Into<String>) -> Self {
        self.push(text, role, false)
    }

    /// A row's name, padded to `width` so the columns after it stay put.
    pub fn key(mut self, text: &str, width: usize, role: Role) -> Self {
        self.spans.push(Span {
            text: pad(text, width),
            role,
            bold: false,
            key: true,
        });
        self
    }

    pub fn head(mut self, row: usize) -> Self {
        self.row = Some(RowPart::Head(row));
        self
    }

    pub fn detail(mut self, row: usize) -> Self {
        self.row = Some(RowPart::Detail(row));
        self
    }

    pub fn plain(&self) -> String {
        self.spans
            .iter()
            .map(|s| s.text.as_str())
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    pub fn width(&self) -> usize {
        self.spans.iter().map(|s| s.text.chars().count()).sum()
    }
}

/// `s` padded with spaces to `width` characters, with at least one space after it.
pub fn pad(s: &str, width: usize) -> String {
    let n = s.chars().count();
    if n + 1 > width {
        format!("{s} ")
    } else {
        format!("{s}{}", " ".repeat(width - n))
    }
}

/// `s` right-aligned in `width` characters.
pub fn right(s: &str, width: usize) -> String {
    let n = s.chars().count();
    if n >= width {
        s.to_string()
    } else {
        format!("{}{s}", " ".repeat(width - n))
    }
}

/// The escape codes that start a span's style; empty for no colour and not bold.
pub fn start(theme: Theme, role: Role, bold: bool, reverse: bool) -> String {
    if theme == Theme::None {
        return String::new();
    }
    let mut codes: Vec<String> = Vec::new();
    if bold {
        codes.push("1".into());
    }
    if reverse {
        codes.push("7".into());
    }
    match theme {
        Theme::None | Theme::Bold => {}
        Theme::Ansi16 => {
            if let Some(c) = Ansi::for_role(role).code() {
                codes.push(c.to_string());
            }
        }
        Theme::Truecolor(p) => {
            let Rgb(r, g, b) = p.colour(role);
            codes.push(format!("38;2;{r};{g};{b}"));
        }
    }
    if codes.is_empty() {
        String::new()
    } else {
        format!("\x1b[{}m", codes.join(";"))
    }
}

/// A line written for `theme`: escape codes around each styled span, nothing around the rest.
pub fn paint(line: &Line, theme: Theme) -> String {
    let mut out = String::new();
    for s in &line.spans {
        let st = start(theme, s.role, s.bold, false);
        if st.is_empty() {
            out.push_str(&s.text);
        } else {
            out.push_str(&st);
            out.push_str(&s.text);
            out.push_str("\x1b[0m");
        }
    }
    out.trim_end().to_string()
}

/// Lines written for `theme`, one to a line.
pub fn paint_all(lines: &[Line], theme: Theme) -> String {
    let mut out = String::new();
    for l in lines {
        out.push_str(&paint(l, theme));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::NORD;

    #[test]
    fn no_colour_writes_no_escape() {
        let l = Line::new().bold("$1").role(Role::Rise, " ▲ 4%");
        assert_eq!(paint(&l, Theme::None), "$1 ▲ 4%");
        assert_eq!(paint(&l, Theme::Bold), "\x1b[1m$1\x1b[0m ▲ 4%");
        assert!(paint(&l, Theme::Truecolor(NORD)).contains("\x1b[38;2;208;135;112m ▲ 4%"));
        assert!(paint(&l, Theme::Ansi16).contains("\x1b[33m"));
    }

    #[test]
    fn padding() {
        assert_eq!(pad("AWS", 6), "AWS   ");
        assert_eq!(pad("Kubernetes", 6), "Kubernetes ");
        assert_eq!(right("$1", 4), "  $1");
    }
}
