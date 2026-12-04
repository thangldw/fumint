//! The types every linter reports with. They mirror the shape of Harper's `Lint`, `Span` and
//! `Suggestion`, so findings from the English linter (feature `en`) convert one to one, but
//! the crate does not need Harper for Vietnamese or Japanese.

/// A half-open range of `char` indices into the checked text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn len(&self) -> usize {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.end == self.start
    }
}

/// What kind of problem a lint reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LintKind {
    Agreement,
    BoundaryError,
    Capitalization,
    Eggcorn,
    Enhancement,
    Formatting,
    Grammar,
    Malapropism,
    #[default]
    Miscellaneous,
    Nonstandard,
    Punctuation,
    Readability,
    Redundancy,
    Regionalism,
    Repetition,
    Spelling,
    Style,
    Typo,
    Usage,
    WordChoice,
    WordOrder,
}

/// A way to fix a lint.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Suggestion {
    /// Replace the text of the span.
    ReplaceWith(Vec<char>),
    /// Insert after the span.
    InsertAfter(Vec<char>),
    /// Remove the text of the span.
    Remove,
}

impl Suggestion {
    /// [`Suggestion::ReplaceWith`] with `value` cased like `template`, letter by letter;
    /// letters past the end of the template keep the case of its last one.
    pub fn replace_with_match_case(value: Vec<char>, template: &[char]) -> Self {
        let mut cases = template
            .iter()
            .filter(|c| c.is_alphabetic())
            .map(|c| c.is_uppercase());
        let mut upper = false;
        let mut out = Vec::with_capacity(value.len());
        for c in value {
            if c.is_alphabetic()
                && let Some(u) = cases.next()
            {
                upper = u;
            }
            if upper {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
        }
        Self::ReplaceWith(out)
    }

    /// Apply the suggestion to `source`.
    pub fn apply(&self, span: Span, source: &mut Vec<char>) {
        match self {
            Self::ReplaceWith(chars) => {
                source.splice(span.start..span.end, chars.iter().copied());
            }
            Self::InsertAfter(chars) => {
                source.splice(span.end..span.end, chars.iter().copied());
            }
            Self::Remove => {
                source.drain(span.start..span.end);
            }
        }
    }
}

/// One problem found in the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lint {
    pub span: Span,
    pub lint_kind: LintKind,
    /// Fixes, best first. May be empty.
    pub suggestions: Vec<Suggestion>,
    pub message: String,
    /// Lower is more urgent; rules of this crate all use 63.
    pub priority: u8,
}

impl Lint {
    /// The text the lint covers.
    pub fn get_str(&self, source: &[char]) -> String {
        source[self.span.start..self.span.end].iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_apply() {
        let mut s: Vec<char> = "ab cd ef".chars().collect();
        Suggestion::ReplaceWith("xyz".chars().collect()).apply(Span::new(3, 5), &mut s);
        Suggestion::InsertAfter("!".chars().collect()).apply(Span::new(0, 2), &mut s);
        Suggestion::Remove.apply(Span::new(7, 10), &mut s);
        assert_eq!(s.iter().collect::<String>(), "ab! xyz");
    }

    #[test]
    fn replacement_follows_the_case_of_the_original() {
        let t: Vec<char> = "Sữa Chữa".chars().collect();
        assert_eq!(
            Suggestion::replace_with_match_case("sửa chữa".chars().collect(), &t),
            Suggestion::ReplaceWith("Sửa Chữa".chars().collect())
        );
    }
}
