//! `.fumint.toml` project configuration.
//!
//! ```toml
//! lang = "auto"                 # "auto" | "vi" | "ja"
//! tone_style = "auto"           # "auto" | "old" | "new"
//! preset = "strict"             # "strict" | "casual" | "technical" | "official" | "business"
//! disabled = ["max_ten"]
//! explain = "vi"                # explain Japanese findings in Vietnamese
//! words = ["FPT", "Kubernetes"] # never flagged
//! dictionary = "words.txt"      # one word per line; default ".fumint-words.txt"
//! vi_dictionary = "Viet74K.txt" # Vietnamese word list enabling the dictionary rules
//!
//! [severity]
//! term = "error"                # "error" | "warning" | "info" | "off"
//!
//! [[term]]
//! expected = "サーバー"
//! patterns = ["サーバ"]
//! note = "社内表記ルール"       # optional reason shown with the finding
//!
//! [[rule]]                      # project regex rule, reported as `custom`
//! name = "no-bikkuri"
//! pattern = "！{2,}"            # Rust regex syntax
//! message = "感嘆符は1つまで"
//! replace = "！"                # optional; $1 / ${name} refer to capture groups
//!
//! [ai]                          # local model for --ai and --rewrite
//! endpoint = "http://127.0.0.1:11434/v1"  # OpenAI-compatible; default is Ollama's
//! model = "qwen2.5:7b"
//! remote = false                # true allows an endpoint that is not on this machine
//! timeout = 120                 # seconds per request
//! ```

use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::vi::ToneStyle;
use crate::{Config, CustomRule, Lang, Severity, Term};

pub const FILE: &str = ".fumint.toml";
pub const WORDS_FILE: &str = ".fumint-words.txt";

/// A parsed configuration file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Project {
    pub config: Config,
    /// Forced language; `None` means detect per paragraph.
    pub lang: Option<Lang>,
    /// Where "add to dictionary" appends, and where extra words were read from.
    pub dictionary: Option<PathBuf>,
    /// Vietnamese word list enabling the dictionary rules (see [`crate::vi::Dictionary`]).
    pub vi_dictionary: Option<PathBuf>,
    /// Local model settings for the optional AI pass.
    pub ai: Ai,
}

/// The `[ai]` table. Kept as plain data so it parses in builds without the `ai` feature.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ai {
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub remote: bool,
    pub timeout: Option<u64>,
}

impl Project {
    /// A checker for these settings, with the Vietnamese word list loaded if one is set.
    pub fn checker(&self, config: Config) -> Result<crate::Checker, String> {
        let checker = crate::Checker::new(config);
        match &self.vi_dictionary {
            Some(path) => {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(checker
                    .with_vi_dictionary(std::sync::Arc::new(crate::vi::Dictionary::parse(&text))))
            }
            None => Ok(checker),
        }
    }
}

fn strings(key: &str, v: &Value) -> Result<Vec<String>, String> {
    let bad = || format!("`{key}` must be an array of strings");
    v.as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|x| x.as_str().map(String::from).ok_or_else(bad))
        .collect()
}

fn string<'a>(key: &str, v: &'a Value) -> Result<&'a str, String> {
    v.as_str()
        .ok_or_else(|| format!("`{key}` must be a string"))
}

/// Parse configuration text. Unknown keys are errors so typos do not pass silently.
/// Returns the settings and the `dictionary` path exactly as written.
pub fn parse(text: &str) -> Result<(Project, Option<String>), String> {
    parse_paths(text).map(|(p, dictionary, _)| (p, dictionary))
}

fn parse_paths(text: &str) -> Result<(Project, Option<String>, Option<String>), String> {
    let table: Table = text
        .parse()
        .map_err(|e: toml::de::Error| e.message().to_string())?;
    let mut p = Project::default();
    let mut dictionary = None;
    let mut vi_dictionary = None;
    let mut preset = None;
    for (key, v) in &table {
        match key.as_str() {
            "lang" => {
                p.lang = match string(key, v)? {
                    "auto" => None,
                    other => {
                        Some(Lang::parse(other).ok_or_else(|| format!("unknown lang: {other}"))?)
                    }
                }
            }
            "dialect" => {
                let name = string(key, v)?;
                p.config.dialect = crate::Dialect::parse(name)
                    .ok_or_else(|| format!("unknown dialect: {name}"))?;
            }
            "tone_style" => {
                p.config.tone_style = match string(key, v)? {
                    "auto" => ToneStyle::Auto,
                    "old" => ToneStyle::Old,
                    "new" => ToneStyle::New,
                    other => return Err(format!("unknown tone_style: {other}")),
                }
            }
            "explain" => {
                p.config.explain_vi = match string(key, v)? {
                    "vi" => true,
                    "none" => false,
                    other => return Err(format!("unknown explain language: {other}")),
                }
            }
            "preset" => {
                let name = string(key, v)?;
                preset = Some(
                    crate::Preset::parse(name).ok_or_else(|| format!("unknown preset: {name}"))?,
                );
            }
            "disabled" => p.config.disabled.extend(strings(key, v)?),
            "words" => p.config.words.extend(strings(key, v)?),
            "dictionary" => dictionary = Some(string(key, v)?.to_string()),
            "vi_dictionary" => vi_dictionary = Some(string(key, v)?.to_string()),
            "severity" => {
                let t = v.as_table().ok_or("`severity` must be a table")?;
                for (rule, level) in t {
                    match string(rule, level)? {
                        "off" => p.config.disabled.push(rule.clone()),
                        "info" => p.config.severity.push((rule.clone(), Severity::Info)),
                        "warning" => p.config.severity.push((rule.clone(), Severity::Warning)),
                        "error" => p.config.severity.push((rule.clone(), Severity::Error)),
                        other => return Err(format!("unknown severity for {rule}: {other}")),
                    }
                }
            }
            "term" => {
                let bad = "`term` must be an array of tables with `expected` and `patterns`";
                for t in v.as_array().ok_or(bad)? {
                    let t = t.as_table().ok_or(bad)?;
                    if let Some(k) = t
                        .keys()
                        .find(|k| !matches!(k.as_str(), "expected" | "patterns" | "note"))
                    {
                        return Err(format!("unknown key in [[term]]: {k}"));
                    }
                    p.config.terms.push(Term {
                        expected: string("expected", t.get("expected").ok_or(bad)?)?.to_string(),
                        patterns: strings("patterns", t.get("patterns").ok_or(bad)?)?,
                        note: match t.get("note") {
                            Some(n) => Some(string("note", n)?.to_string()),
                            None => None,
                        },
                    });
                }
            }
            "rule" => {
                let bad = "`rule` must be an array of tables with `name`, `pattern` and `message`";
                for t in v.as_array().ok_or(bad)? {
                    let t = t.as_table().ok_or(bad)?;
                    if let Some(k) = t
                        .keys()
                        .find(|k| !matches!(k.as_str(), "name" | "pattern" | "message" | "replace"))
                    {
                        return Err(format!("unknown key in [[rule]]: {k}"));
                    }
                    let field = |k: &str| -> Result<String, String> {
                        Ok(string(k, t.get(k).ok_or(bad)?)?.to_string())
                    };
                    let rule = CustomRule {
                        name: field("name")?,
                        pattern: field("pattern")?,
                        message: field("message")?,
                        replace: match t.get("replace") {
                            Some(r) => Some(string("replace", r)?.to_string()),
                            None => None,
                        },
                    };
                    let re = regex::Regex::new(&rule.pattern)
                        .map_err(|e| format!("[[rule]] {}: {e}", rule.name))?;
                    if re.is_match("") {
                        return Err(format!(
                            "[[rule]] {}: pattern matches empty text",
                            rule.name
                        ));
                    }
                    if p.config.rules.iter().any(|r| r.name == rule.name) {
                        return Err(format!("[[rule]] {}: name used twice", rule.name));
                    }
                    p.config.rules.push(rule);
                }
            }
            "ai" => {
                let t = v.as_table().ok_or("`ai` must be a table")?;
                for (k, v) in t {
                    match k.as_str() {
                        "endpoint" => p.ai.endpoint = Some(string(k, v)?.to_string()),
                        "model" => p.ai.model = Some(string(k, v)?.to_string()),
                        "remote" => {
                            p.ai.remote = v.as_bool().ok_or("`remote` must be true or false")?
                        }
                        "timeout" => {
                            p.ai.timeout = Some(
                                v.as_integer()
                                    .and_then(|n| u64::try_from(n).ok())
                                    .ok_or("`timeout` must be a number of seconds")?,
                            )
                        }
                        other => return Err(format!("unknown key in [ai]: {other}")),
                    }
                }
            }
            other => return Err(format!("unknown key: {other}")),
        }
    }
    if let Some(preset) = preset {
        p.config = p.config.with_preset(preset);
    }
    Ok((p, dictionary, vi_dictionary))
}

/// Nearest [`FILE`] in `start` or one of its ancestors.
pub fn discover(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|d| d.join(FILE))
        .find(|p| p.is_file())
}

fn read_words(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

/// Load a configuration file and the word list next to it.
pub fn load(path: &Path) -> Result<Project, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (mut p, dictionary, vi_dictionary) =
        parse_paths(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    p.vi_dictionary = vi_dictionary.map(|d| dir.join(d));
    let words = dir.join(dictionary.as_deref().unwrap_or(WORDS_FILE));
    if dictionary.is_some() && !words.is_file() {
        return Err(format!(
            "{}: dictionary not found: {}",
            path.display(),
            words.display()
        ));
    }
    p.config.words.extend(read_words(&words));
    p.dictionary = Some(words);
    Ok(p)
}

/// Append `word` to the word list at `path`, creating the file if needed.
pub fn add_word(path: &Path, word: &str) -> Result<(), String> {
    use std::io::Write;
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    if existing.lines().any(|l| l.trim() == word) {
        return Ok(());
    }
    let sep = if existing.is_empty() || existing.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| writeln!(f, "{sep}{word}"))
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_key() {
        let (p, dict) = parse(
            r#"
lang = "ja"
tone_style = "new"
disabled = ["max_ten"]
words = ["FPT"]
dictionary = "w.txt"
[severity]
term = "error"
spacing = "off"
[[term]]
expected = "サーバー"
patterns = ["サーバ"]
"#,
        )
        .unwrap();
        assert_eq!(p.lang, Some(Lang::Ja));
        assert_eq!(p.config.tone_style, ToneStyle::New);
        assert_eq!(p.config.disabled, ["max_ten", "spacing"]);
        assert_eq!(p.config.words, ["FPT"]);
        assert_eq!(p.config.severity, [("term".to_string(), Severity::Error)]);
        assert_eq!(p.config.terms[0].expected, "サーバー");
        assert_eq!(dict.as_deref(), Some("w.txt"));
    }

    #[test]
    fn rejects_typos() {
        assert_eq!(parse("disable = []").unwrap_err(), "unknown key: disable");
        assert!(parse("lang = \"xx\"").is_err());
        assert!(parse("dialect = \"klingon\"").is_err());
        assert_eq!(
            parse("lang = \"en\"\ndialect = \"british\"")
                .unwrap()
                .0
                .config
                .dialect,
            crate::Dialect::British
        );
        assert!(parse("[[term]]\nexpected = \"a\"").is_err());
    }

    #[test]
    fn parses_regex_rules() {
        let (p, _) = parse(
            r#"
[[rule]]
name = "no-bikkuri"
pattern = "！{2,}"
message = "感嘆符は1つまで"
replace = "！"
"#,
        )
        .unwrap();
        assert_eq!(p.config.rules[0].name, "no-bikkuri");
        assert_eq!(p.config.rules[0].replace.as_deref(), Some("！"));
        assert!(parse("[[rule]]\nname = \"a\"\npattern = \"(\"\nmessage = \"m\"").is_err());
        assert!(parse("[[rule]]\nname = \"a\"\npattern = \"x*\"\nmessage = \"m\"").is_err());
        assert!(parse("[[rule]]\nname = \"a\"\npattern = \"x\"").is_err());
        assert!(
            parse("[[rule]]\nname = \"a\"\npattern = \"x\"\nmessage = \"m\"\nfix = \"y\"").is_err()
        );
        let twice = "[[rule]]\nname = \"a\"\npattern = \"x\"\nmessage = \"m\"\n".repeat(2);
        assert!(parse(&twice).unwrap_err().contains("used twice"));
    }

    #[test]
    fn loads_word_list_and_appends() {
        let dir = std::env::temp_dir().join(format!("fumint-config-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(dir.join(FILE), "words = [\"A\"]\n").unwrap();
        std::fs::write(dir.join(WORDS_FILE), "# names\nB\n").unwrap();
        let found = discover(&dir.join("docs")).unwrap();
        let p = load(&found).unwrap();
        assert_eq!(p.config.words, ["A", "B"]);
        let words = p.dictionary.unwrap();
        add_word(&words, "C").unwrap();
        add_word(&words, "C").unwrap();
        assert_eq!(std::fs::read_to_string(&words).unwrap(), "# names\nB\nC\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
