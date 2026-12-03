//! Minimal CLI: `sumi [--lang=vi|ja] [FILE]` lints FILE (or stdin) and prints one line per lint.

use std::io::Read;
use std::process::ExitCode;

use sumi::{Lang, Lint, Suggestion, detect_lang, vi};

fn usage() -> ExitCode {
    eprintln!("usage: sumi [--lang=vi|ja] [FILE]   (reads stdin when FILE is omitted or '-')");
    ExitCode::from(2)
}

fn describe(s: &Suggestion) -> String {
    match s {
        Suggestion::ReplaceWith(c) => format!("replace with “{}”", c.iter().collect::<String>()),
        Suggestion::InsertAfter(c) => format!("insert “{}” after", c.iter().collect::<String>()),
        Suggestion::Remove => "remove".to_string(),
    }
}

fn line_col(chars: &[char], idx: usize) -> (usize, usize) {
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

fn run(lang: Lang, text: &str) -> Result<Vec<Lint>, String> {
    match lang {
        Lang::Vi => Ok(vi::Linter::new().lint(text)),
        #[cfg(feature = "ja")]
        Lang::Ja => sumi::ja::Linter::new()?.lint(text),
        #[cfg(not(feature = "ja"))]
        Lang::Ja => Err("built without the `ja` feature".to_string()),
    }
}

fn main() -> ExitCode {
    let mut lang = None;
    let mut path = None;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--lang=vi" => lang = Some(Lang::Vi),
            "--lang=ja" => lang = Some(Lang::Ja),
            "-h" | "--help" => return usage(),
            s if s.starts_with("--") => return usage(),
            _ => path = Some(a),
        }
    }
    let mut text = String::new();
    let read = match path.as_deref() {
        None | Some("-") => std::io::stdin().read_to_string(&mut text).map(|_| ()),
        Some(p) => std::fs::read_to_string(p).map(|t| text = t),
    };
    if let Err(e) = read {
        eprintln!("sumi: {e}");
        return ExitCode::from(2);
    }
    let lang = lang.or_else(|| detect_lang(&text)).unwrap_or(Lang::Vi);
    let lints = match run(lang, &text) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("sumi: {e}");
            return ExitCode::from(2);
        }
    };
    let chars: Vec<char> = text.chars().collect();
    for l in &lints {
        let (line, col) = line_col(&chars, l.span.start);
        let sugg: Vec<String> = l.suggestions.iter().map(describe).collect();
        let tail = if sugg.is_empty() {
            String::new()
        } else {
            format!("  → {}", sugg.join(" | "))
        };
        println!(
            "{line}:{col}\t{:?}\t“{}”\t{}{tail}",
            l.lint_kind,
            l.get_str(&chars),
            l.message
        );
    }
    eprintln!("{} lint(s)", lints.len());
    ExitCode::SUCCESS
}
