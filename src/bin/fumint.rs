//! `fumint`: lint Vietnamese / Japanese text from files or stdin.

use std::io::Read;
use std::process::ExitCode;

use fumint::vi::ToneStyle;
use fumint::{Checker, Config, Lang, Suggestion, apply_first_suggestions};

const USAGE: &str = "\
usage: fumint [OPTIONS] [FILE...]          (stdin when no FILE or '-')

options:
  --lang=vi|ja           force the language (default: detect per input)
  --disable=RULE[,RULE]  turn rules off (repeatable)
  --tone-style=auto|old|new
                         Vietnamese tone placement in oa/oe/uy (default: auto)
  --format=text|json     output format (default: text)
  --fix                  print the input with the first suggestion of each lint applied
  --write                with --fix: rewrite FILEs in place instead of printing
  --list-rules           print rule names and descriptions
  -h, --help

exit status: 0 no lints (or --fix), 1 lints found, 2 usage or I/O error";

struct Opts {
    lang: Option<Lang>,
    config: Config,
    json: bool,
    fix: bool,
    write: bool,
    files: Vec<String>,
}

fn parse() -> Result<Option<Opts>, String> {
    let mut o = Opts {
        lang: None,
        config: Config::default(),
        json: false,
        fix: false,
        write: false,
        files: Vec::new(),
    };
    for a in std::env::args().skip(1) {
        let (k, v) = a
            .split_once('=')
            .map_or((a.as_str(), None), |(k, v)| (k, Some(v)));
        match (k, v) {
            ("-h" | "--help", None) => {
                println!("{USAGE}");
                return Ok(None);
            }
            ("--list-rules", None) => {
                for (lang, tag) in [(Lang::Vi, "vi"), (Lang::Ja, "ja")] {
                    for r in Checker::rules(lang) {
                        println!("{tag}\t{}\t{}", r.name, r.description);
                    }
                }
                return Ok(None);
            }
            ("--lang", Some("vi")) => o.lang = Some(Lang::Vi),
            ("--lang", Some("ja")) => o.lang = Some(Lang::Ja),
            ("--disable", Some(v)) => o
                .config
                .disabled
                .extend(v.split(',').filter(|s| !s.is_empty()).map(String::from)),
            ("--tone-style", Some(v)) => {
                o.config.tone_style = match v {
                    "auto" => ToneStyle::Auto,
                    "old" => ToneStyle::Old,
                    "new" => ToneStyle::New,
                    _ => return Err(format!("bad --tone-style: {v}")),
                }
            }
            ("--format", Some("text")) => o.json = false,
            ("--format", Some("json")) => o.json = true,
            ("--fix", None) => o.fix = true,
            ("--write", None) => o.write = true,
            _ if a.starts_with("--") => return Err(format!("unknown option: {a}")),
            _ => o.files.push(a),
        }
    }
    if o.write && (!o.fix || o.files.is_empty() || o.files.iter().any(|f| f == "-")) {
        return Err("--write needs --fix and FILE arguments".into());
    }
    if o.files.is_empty() {
        o.files.push("-".into());
    }
    Ok(Some(o))
}

fn describe(s: &Suggestion) -> String {
    match s {
        Suggestion::ReplaceWith(c) => format!("replace with “{}”", c.iter().collect::<String>()),
        Suggestion::InsertAfter(c) => format!("insert “{}” after", c.iter().collect::<String>()),
        Suggestion::Remove => "remove".to_string(),
    }
}

fn read(file: &str) -> std::io::Result<String> {
    if file == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s)?;
        Ok(s)
    } else {
        std::fs::read_to_string(file)
    }
}

fn main() -> ExitCode {
    let o = match parse() {
        Ok(Some(o)) => o,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fumint: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let checker = Checker::new(o.config.clone());
    let multi = o.files.len() > 1;
    let (mut total, mut json_items) = (0usize, Vec::new());
    for file in &o.files {
        let text = match read(file) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("fumint: {file}: {e}");
                return ExitCode::from(2);
            }
        };
        let (lang, lints) = match checker.lint(&text, o.lang) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("fumint: {file}: {e}");
                return ExitCode::from(2);
            }
        };
        total += lints.len();
        if o.fix {
            let fixed = apply_first_suggestions(&text, &lints);
            if o.write {
                if fixed != text
                    && let Err(e) = std::fs::write(file, &fixed)
                {
                    eprintln!("fumint: {file}: {e}");
                    return ExitCode::from(2);
                }
            } else {
                print!("{fixed}");
            }
            continue;
        }
        let chars: Vec<char> = text.chars().collect();
        for l in &lints {
            if o.json {
                json_items.push(fumint::json::lint(Some(file), lang, &chars, l));
                continue;
            }
            let (line, col) = fumint::json::line_col(&chars, l.span.start);
            let sugg: Vec<String> = l.suggestions.iter().map(describe).collect();
            let tail = if sugg.is_empty() {
                String::new()
            } else {
                format!("  → {}", sugg.join(" | "))
            };
            let prefix = if multi {
                format!("{file}:")
            } else {
                String::new()
            };
            println!(
                "{prefix}{line}:{col}\t{:?}\t“{}”\t{}{tail}",
                l.lint_kind,
                l.get_str(&chars),
                l.message
            );
        }
    }
    if o.json {
        println!("[{}]", json_items.join(","));
    } else if !o.fix {
        eprintln!("{total} lint(s)");
    }
    if o.fix || total == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
