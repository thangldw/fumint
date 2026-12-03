//! Vietnamese and Japanese linters that emit [`harper_core`] lints.
//!
//! Harper's `Document`/`Linter` pipeline is tied to English (Brill tagger, English dictionary,
//! whitespace-only words; Japanese text lexes to `Unlintable`), so each language here has its own
//! tokenizer and rule set. Only the output types are shared, which keeps LSP/WASM glue reusable.

pub use harper_core::Span;
pub use harper_core::linting::{Lint, LintKind, Suggestion};

pub mod json;
pub mod vi;

#[cfg(feature = "ja")]
pub mod ja;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Vi,
    Ja,
}

/// Name and description of a rule, for settings UIs.
#[derive(Debug, Clone, Copy)]
pub struct RuleInfo {
    pub name: &'static str,
    pub description: &'static str,
}

pub(crate) fn lint(
    span: Span<char>,
    kind: LintKind,
    message: impl Into<String>,
    suggestions: Vec<Suggestion>,
) -> Lint {
    Lint {
        span,
        lint_kind: kind,
        suggestions,
        message: message.into(),
        priority: 63,
    }
}

/// Guess the language of `text`. Japanese needs at least one kana (Han alone is ambiguous with
/// Chinese); Vietnamese needs a letter that is specific to its orthography.
pub fn detect_lang(text: &str) -> Option<Lang> {
    if text.chars().any(|c| ('\u{3040}'..='\u{30FF}').contains(&c)) {
        return Some(Lang::Ja);
    }
    let vi = text.chars().any(|c| {
        matches!(c, 'đ' | 'Đ' | 'ơ' | 'Ơ' | 'ư' | 'Ư' | 'ă' | 'Ă')
            || ('\u{1EA0}'..='\u{1EF9}').contains(&c)
    });
    vi.then_some(Lang::Vi)
}

/// User-facing settings shared by the CLI, the language server and the WASM build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// Rule names to turn off (either language; unknown names are ignored).
    pub disabled: Vec<String>,
    pub tone_style: vi::ToneStyle,
}

/// Both linters behind one entry point. The Japanese analyzer loads lazily on first use, so
/// Vietnamese-only callers never pay for the dictionary.
pub struct Checker {
    vi: vi::Linter,
    #[cfg(feature = "ja")]
    ja: std::sync::OnceLock<Result<ja::Linter, String>>,
    config: Config,
}

impl Checker {
    pub fn new(config: Config) -> Self {
        let mut v = vi::Linter::new().with_tone_style(config.tone_style);
        for name in &config.disabled {
            v = v.disable(name);
        }
        Self {
            vi: v,
            #[cfg(feature = "ja")]
            ja: std::sync::OnceLock::new(),
            config,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// All rule names and descriptions, per language.
    pub fn rules(lang: Lang) -> &'static [RuleInfo] {
        match lang {
            Lang::Vi => vi::Linter::rules(),
            #[cfg(feature = "ja")]
            Lang::Ja => ja::Linter::rules(),
            #[cfg(not(feature = "ja"))]
            Lang::Ja => &[],
        }
    }

    /// Lint `text` in `lang`, or in the detected language (Vietnamese when undetectable).
    pub fn lint(&self, text: &str, lang: Option<Lang>) -> Result<(Lang, Vec<Lint>), String> {
        let lang = lang.or_else(|| detect_lang(text)).unwrap_or(Lang::Vi);
        let lints = match lang {
            Lang::Vi => self.vi.lint(text),
            #[cfg(feature = "ja")]
            Lang::Ja => {
                let l = self.ja.get_or_init(|| {
                    let mut l = ja::Linter::new()?;
                    for name in &self.config.disabled {
                        l = l.disable(name);
                    }
                    Ok(l)
                });
                l.as_ref().map_err(Clone::clone)?.lint(text)?
            }
            #[cfg(not(feature = "ja"))]
            Lang::Ja => return Err("built without the `ja` feature".into()),
        };
        Ok((lang, lints))
    }
}

/// Apply the first suggestion of each lint to `text`, last span first so offsets stay valid.
/// Overlapping lints are skipped. Useful for tests and batch fixing.
pub fn apply_first_suggestions(text: &str, lints: &[Lint]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let mut sorted: Vec<&Lint> = lints.iter().filter(|l| !l.suggestions.is_empty()).collect();
    sorted.sort_by_key(|l| (l.span.start, l.span.end));
    let mut limit = usize::MAX;
    for l in sorted.into_iter().rev() {
        if l.span.end > limit {
            continue;
        }
        l.suggestions[0].apply(l.span, &mut chars);
        limit = l.span.start;
    }
    chars.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_languages() {
        assert_eq!(detect_lang("私は日本語を話します"), Some(Lang::Ja));
        assert_eq!(detect_lang("Tôi đang học tiếng Việt"), Some(Lang::Vi));
        assert_eq!(detect_lang("plain english"), None);
        assert_eq!(detect_lang("café"), None);
    }
}
