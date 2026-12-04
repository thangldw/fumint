//! English, checked by [Harper](https://writewithharper.com)'s linters.
//!
//! Harper does the work; this module runs it on the English parts of a document and converts
//! its lints to the types of this crate. Rules keep Harper's names (`SpellCheck`, `AnA`, …).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use harper_core::linting::{LintGroup, LintKind as Kind, Suggestion as Fix};
use harper_core::spell::{Dictionary, FstDictionary};
use harper_core::{Dialect as HarperDialect, Document};

use crate::{Dialect, Lint, LintKind, RuleInfo, Span, Suggestion};

/// Whether `word` is in Harper's English dictionary, in any letter case.
pub fn is_word(word: &[char]) -> bool {
    FstDictionary::curated().contains_word(word)
}

fn group(dialect: Dialect) -> LintGroup {
    let dialect = match dialect {
        Dialect::American => HarperDialect::American,
        Dialect::British => HarperDialect::British,
        Dialect::Australian => HarperDialect::Australian,
        Dialect::Canadian => HarperDialect::Canadian,
        Dialect::Indian => HarperDialect::Indian,
    };
    LintGroup::new_curated(FstDictionary::curated(), dialect)
}

/// Rule names and descriptions, read from Harper once and kept for the life of the process.
fn table() -> &'static (Vec<RuleInfo>, HashMap<&'static str, &'static str>) {
    static TABLE: OnceLock<(Vec<RuleInfo>, HashMap<&'static str, &'static str>)> = OnceLock::new();
    TABLE.get_or_init(|| {
        let g = group(Dialect::American);
        let mut rules: Vec<RuleInfo> = g
            .all_descriptions()
            .into_iter()
            .map(|(name, description)| RuleInfo {
                name: Box::leak(name.to_string().into_boxed_str()),
                description: Box::leak(description.to_string().into_boxed_str()),
            })
            .collect();
        rules.sort_by_key(|r| r.name);
        let names = rules.iter().map(|r| (r.name, r.name)).collect();
        (rules, names)
    })
}

fn kind(k: Kind) -> LintKind {
    match k {
        Kind::Agreement => LintKind::Agreement,
        Kind::BoundaryError => LintKind::BoundaryError,
        Kind::Capitalization => LintKind::Capitalization,
        Kind::Eggcorn => LintKind::Eggcorn,
        Kind::Enhancement => LintKind::Enhancement,
        Kind::Formatting => LintKind::Formatting,
        Kind::Grammar => LintKind::Grammar,
        Kind::Malapropism => LintKind::Malapropism,
        Kind::Miscellaneous => LintKind::Miscellaneous,
        Kind::Nonstandard => LintKind::Nonstandard,
        Kind::Punctuation => LintKind::Punctuation,
        Kind::Readability => LintKind::Readability,
        Kind::Redundancy => LintKind::Redundancy,
        Kind::Regionalism => LintKind::Regionalism,
        Kind::Repetition => LintKind::Repetition,
        Kind::Spelling => LintKind::Spelling,
        Kind::Style => LintKind::Style,
        Kind::Typo => LintKind::Typo,
        Kind::Usage => LintKind::Usage,
        Kind::WordChoice => LintKind::WordChoice,
        Kind::WordOrder => LintKind::WordOrder,
    }
}

pub struct Linter {
    group: Mutex<LintGroup>,
}

impl Linter {
    pub fn new(dialect: Dialect) -> Self {
        Self {
            group: Mutex::new(group(dialect)),
        }
    }

    /// Turn a rule off by Harper's name for it. Unknown names are ignored.
    pub fn disable(self, name: &str) -> Self {
        {
            let mut g = self.group.lock().unwrap();
            if g.contains_key(name) {
                g.config.set_rule_enabled(name, false);
            }
        }
        self
    }

    pub fn rules() -> &'static [RuleInfo] {
        &table().0
    }

    /// Lint `src` as plain English. Spans are `char` offsets into `src`.
    pub fn lint_tagged(&self, src: &[char]) -> Vec<(&'static str, Lint)> {
        let text: String = src.iter().collect();
        let dictionary = FstDictionary::curated();
        let document = Document::new_plain_english(&text, &*dictionary);
        let found = self.group.lock().unwrap().organized_lints(&document);
        let names = &table().1;
        let mut out = Vec::new();
        for (rule, lints) in found {
            let Some(&rule) = names.get(rule.as_str()) else {
                continue;
            };
            for l in lints {
                let suggestions = l
                    .suggestions
                    .into_iter()
                    .map(|s| match s {
                        Fix::ReplaceWith(c) => Suggestion::ReplaceWith(c),
                        Fix::InsertAfter(c) => Suggestion::InsertAfter(c),
                        Fix::Remove => Suggestion::Remove,
                    })
                    .collect();
                out.push((
                    rule,
                    Lint {
                        span: Span::new(l.span.start, l.span.end),
                        lint_kind: kind(l.lint_kind),
                        suggestions,
                        message: l.message,
                        priority: l.priority,
                    },
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_fixes_english_mistakes() {
        let src: Vec<char> = "This is an test of the the sistem.".chars().collect();
        let found = Linter::new(Dialect::American).lint_tagged(&src);
        let rules: Vec<&str> = found.iter().map(|f| f.0).collect();
        assert!(rules.contains(&"AnA"), "{rules:?}");
        assert!(rules.contains(&"RepeatedWords"), "{rules:?}");
        assert!(rules.contains(&"SpellCheck"), "{rules:?}");
        assert!(is_word(&['T', 'e', 's', 't']) && !is_word(&['x', 'o', 'n', 'g']));
        assert!(Linter::rules().iter().any(|r| r.name == "SpellCheck"));
    }
}
