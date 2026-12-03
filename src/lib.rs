//! Vietnamese and Japanese linters that emit [`harper_core`] lints.
//!
//! Harper's `Document`/`Linter` pipeline is tied to English (Brill tagger, English dictionary,
//! whitespace-only words; Japanese text lexes to `Unlintable`), so each language here has its own
//! tokenizer and rule set. Only the output types are shared, which keeps LSP/WASM glue reusable.

pub use harper_core::Span;
pub use harper_core::linting::{Lint, LintKind, Suggestion};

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
    if text
        .chars()
        .any(|c| ('\u{3040}'..='\u{30FF}').contains(&c))
    {
        return Some(Lang::Ja);
    }
    let vi = text.chars().any(|c| {
        matches!(c, 'đ' | 'Đ' | 'ơ' | 'Ơ' | 'ư' | 'Ư' | 'ă' | 'Ă')
            || ('\u{1EA0}'..='\u{1EF9}').contains(&c)
    });
    vi.then_some(Lang::Vi)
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
