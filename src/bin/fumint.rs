//! `fumint`: lint Vietnamese / Japanese text from files or stdin.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use fumint::doc::Format;
use fumint::vi::ToneStyle;
use fumint::{Checker, Lang, Severity, Suggestion, config};

const USAGE: &str = "\
usage: fumint [OPTIONS] [FILE...]          (stdin when no FILE or '-')

options:
  --lang=vi|ja           force one language (default: detect per paragraph)
  --markdown | --html | --latex | --plain
                         input format (default: by extension, including source code,
                         where only comments are checked; stdin is plain)
  --disable=RULE[,RULE]  turn rules off (repeatable)
  --tone-style=auto|old|new
                         Vietnamese tone placement in oa/oe/uy (default: auto)
  --preset=strict|casual|technical|official|business
                         strict: advice counts as warnings; casual: colloquial forms pass;
                         technical: katakana long vowels (サーバー); official: strict, and
                         colloquial forms are errors; business: wording for correspondence
  --explain=vi           explain Japanese findings in Vietnamese (for learners)
  --vi-dict=PATH         Vietnamese word list (one entry per line, or hunspell .dic);
                         enables the unknown_syllable and stray_syllable rules
  --config=PATH          configuration file (default: nearest .fumint.toml)
  --no-config            ignore configuration files
  --format=text|json|github
                         output format (default: text); github prints workflow
                         annotations that show up on pull requests
  --stats                print counts per rule instead of each finding
  --fix                  print the input with the first suggestion of each finding applied
  --write                with --fix: rewrite FILEs in place instead of printing
  --list-rules           print rule names and descriptions
  -h, --help

exit status: 0 nothing at warning level or above (or --fix), 1 findings, 2 usage or I/O error";

#[derive(Default)]
struct Opts {
    lang: Option<Lang>,
    format: Option<Format>,
    disabled: Vec<String>,
    tone_style: Option<ToneStyle>,
    config: Option<String>,
    no_config: bool,
    explain_vi: bool,
    vi_dict: Option<String>,
    preset: Option<fumint::Preset>,
    github: bool,
    json: bool,
    stats: bool,
    fix: bool,
    write: bool,
    files: Vec<String>,
}

fn parse() -> Result<Option<Opts>, String> {
    let mut o = Opts::default();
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
            ("--markdown", None) => o.format = Some(Format::Markdown),
            ("--html", None) => o.format = Some(Format::Html),
            ("--latex", None) => o.format = Some(Format::Latex),
            ("--plain", None) => o.format = Some(Format::Plain),
            ("--disable", Some(v)) => o
                .disabled
                .extend(v.split(',').filter(|s| !s.is_empty()).map(String::from)),
            ("--tone-style", Some(v)) => {
                o.tone_style = Some(match v {
                    "auto" => ToneStyle::Auto,
                    "old" => ToneStyle::Old,
                    "new" => ToneStyle::New,
                    _ => return Err(format!("bad --tone-style: {v}")),
                })
            }
            ("--explain", Some("vi")) => o.explain_vi = true,
            ("--preset", Some(v)) => {
                o.preset =
                    Some(fumint::Preset::parse(v).ok_or_else(|| format!("bad --preset: {v}"))?)
            }
            ("--format", Some("github")) => o.github = true,
            ("--vi-dict", Some(v)) => o.vi_dict = Some(v.to_string()),
            ("--config", Some(v)) => o.config = Some(v.to_string()),
            ("--no-config", None) => o.no_config = true,
            ("--format", Some("text")) => o.json = false,
            ("--format", Some("json")) => o.json = true,
            ("--stats", None) => o.stats = true,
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

/// Project settings with command-line options applied on top.
fn settings(o: &Opts) -> Result<(Checker, Option<Lang>), String> {
    let path = match (&o.config, o.no_config) {
        (_, true) => None,
        (Some(p), _) => Some(Path::new(p).to_path_buf()),
        (None, _) => std::env::current_dir()
            .ok()
            .and_then(|d| config::discover(&d)),
    };
    let mut project = match path {
        Some(p) => config::load(&p)?,
        None => config::Project::default(),
    };
    if let Some(d) = &o.vi_dict {
        project.vi_dictionary = Some(Path::new(d).to_path_buf());
    }
    let mut cfg = project.config.clone();
    if let Some(p) = o.preset {
        cfg = cfg.with_preset(p);
    }
    cfg.disabled.extend(o.disabled.iter().cloned());
    if let Some(t) = o.tone_style {
        cfg.tone_style = t;
    }
    cfg.explain_vi |= o.explain_vi;
    Ok((project.checker(cfg)?, o.lang.or(project.lang)))
}

fn describe(s: &Suggestion) -> String {
    match s {
        Suggestion::ReplaceWith(c) => format!("replace with “{}”", c.iter().collect::<String>()),
        Suggestion::InsertAfter(c) => format!("insert “{}” after", c.iter().collect::<String>()),
        Suggestion::Remove => "remove".to_string(),
    }
}

/// A GitHub Actions workflow command; GitHub shows it on the changed line of a pull request.
fn annotation(file: &str, chars: &[char], f: &fumint::Finding) -> String {
    let (line, col) = fumint::json::line_col(chars, f.lint.span.start);
    let level = match f.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "notice",
    };
    let data = |s: &str| {
        s.replace('%', "%25")
            .replace('\r', "%0D")
            .replace('\n', "%0A")
    };
    let prop = |s: &str| data(s).replace(':', "%3A").replace(',', "%2C");
    format!(
        "::{level} file={},line={line},col={col},title={}::{}",
        prop(file),
        prop(&format!("fumint: {}", f.rule)),
        data(&f.lint.message)
    )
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

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("fumint: {msg}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let o = match parse() {
        Ok(Some(o)) => o,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => return fail(format!("{e}\n\n{USAGE}")),
    };
    let (checker, lang) = match settings(&o) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    let multi = o.files.len() > 1;
    let (mut total, mut failing, mut json_items) = (0usize, 0usize, Vec::new());
    let mut per_rule: BTreeMap<&'static str, usize> = BTreeMap::new();
    for file in &o.files {
        let text = match read(file) {
            Ok(t) => t,
            Err(e) => return fail(format!("{file}: {e}")),
        };
        let format = o.format.unwrap_or_else(|| Format::from_path(file));
        let found = match checker.check(&text, lang, format) {
            Ok(r) => r,
            Err(e) => return fail(format!("{file}: {e}")),
        };
        total += found.len();
        failing += found
            .iter()
            .filter(|f| f.severity >= Severity::Warning)
            .count();
        if o.fix {
            let fixed = fumint::fix(&text, &found);
            if o.write {
                if fixed != text
                    && let Err(e) = std::fs::write(file, &fixed)
                {
                    return fail(format!("{file}: {e}"));
                }
            } else {
                print!("{fixed}");
            }
            continue;
        }
        let chars: Vec<char> = text.chars().collect();
        for f in &found {
            *per_rule.entry(f.rule).or_default() += 1;
            if o.json {
                json_items.push(fumint::json::finding(Some(file), &chars, f));
                continue;
            }
            if o.stats {
                continue;
            }
            if o.github {
                println!("{}", annotation(file, &chars, f));
                continue;
            }
            let l = &f.lint;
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
                "{prefix}{line}:{col}\t{}\t{}\t“{}”\t{}{tail}",
                f.severity.as_str(),
                f.rule,
                l.get_str(&chars),
                l.message.replace('\n', "\n\t\t\t")
            );
        }
    }
    if o.json {
        println!("[{}]", json_items.join(","));
    } else if o.stats && !o.fix {
        for (rule, n) in &per_rule {
            println!("{n}\t{rule}");
        }
        println!("{total}\ttotal ({} file(s))", o.files.len());
    } else if !o.fix {
        eprintln!("{total} finding(s)");
    }
    if o.fix || failing == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
