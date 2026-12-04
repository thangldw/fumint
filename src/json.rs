//! Dependency-free JSON encoding of lints, shared by the CLI and the WASM build.

use crate::{Finding, Lang, Suggestion};

pub fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn suggestion(s: &Suggestion) -> String {
    let (kind, text) = match s {
        Suggestion::ReplaceWith(c) => ("replace", c.iter().collect()),
        Suggestion::InsertAfter(c) => ("insert_after", c.iter().collect()),
        Suggestion::Remove => ("remove", String::new()),
    };
    format!("{{\"kind\":\"{kind}\",\"text\":{}}}", string(&text))
}

/// 1-based line and column (in chars) of char index `idx`.
pub fn line_col(chars: &[char], idx: usize) -> (usize, usize) {
    let (mut line, mut col) = (1, 1);
    for &c in &chars[..idx.min(chars.len())] {
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn utf16_offset(chars: &[char], idx: usize) -> usize {
    chars[..idx.min(chars.len())]
        .iter()
        .map(|c| c.len_utf16())
        .sum()
}

/// One finding as a JSON object. `start`/`end` are char offsets; `start16`/`end16` are UTF-16
/// offsets (JavaScript string indices).
pub fn finding(file: Option<&str>, chars: &[char], f: &Finding) -> String {
    let l = &f.lint;
    let (line, col) = line_col(chars, l.span.start);
    let sugg: Vec<String> = l.suggestions.iter().map(suggestion).collect();
    let file = file
        .map(|f| format!("\"file\":{},", string(f)))
        .unwrap_or_default();
    format!(
        "{{{file}\"lang\":\"{}\",\"line\":{line},\"column\":{col},\"start\":{},\"end\":{},\"start16\":{},\"end16\":{},\"rule\":\"{}\",\"severity\":\"{}\",\"kind\":\"{:?}\",\"text\":{},\"message\":{},\"suggestions\":[{}]}}",
        match f.lang {
            Lang::Vi => "vi",
            Lang::Ja => "ja",
        },
        l.span.start,
        l.span.end,
        utf16_offset(chars, l.span.start),
        utf16_offset(chars, l.span.end),
        f.rule,
        f.severity.as_str(),
        l.lint_kind,
        string(&l.get_str(chars)),
        string(&l.message),
        sugg.join(",")
    )
}
