//! Vietnamese and Japanese linters that emit [`harper_core`] lints.
//!
//! Harper's `Document`/`Linter` pipeline is tied to English (Brill tagger, English dictionary,
//! whitespace-only words; Japanese text lexes to `Unlintable`), so each language here has its own
//! tokenizer and rule set. Only the output types are shared, which keeps LSP/WASM glue reusable.

pub use harper_core::Span;
pub use harper_core::linting::{Lint, LintKind, Suggestion};

#[cfg(feature = "ai")]
pub mod ai;
#[cfg(feature = "config")]
pub mod config;
pub mod doc;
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

/// How much a finding matters. Only `Warning` and `Error` make the CLI exit non-zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Severity {
    Info,
    #[default]
    Warning,
    Error,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// A terminology entry: any of `patterns` should be written as `expected`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub expected: String,
    pub patterns: Vec<String>,
    /// Why, shown in the message instead of the generic "project term" wording.
    pub note: Option<String>,
}

/// User-facing settings shared by the CLI, the language server and the WASM build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// Rule names to turn off (either language; unknown names are ignored).
    pub disabled: Vec<String>,
    pub tone_style: vi::ToneStyle,
    /// Words that are never flagged (names, jargon). Any lint touching one is dropped.
    pub words: Vec<String>,
    /// Project terminology, reported by the `term` rule.
    pub terms: Vec<Term>,
    /// Per-rule severity overrides.
    pub severity: Vec<(String, Severity)>,
    /// Append a Vietnamese explanation to Japanese findings (for learners of Japanese).
    pub explain_vi: bool,
}

/// A named bundle of settings for a kind of writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Formal documents: advisory rules count as warnings.
    Strict,
    /// Chat, blogs and other informal writing: colloquial forms are accepted.
    Casual,
    /// Technical documentation: katakana loanwords keep their long vowel mark (サーバー).
    Technical,
    /// Official documents (văn bản hành chính, 公用文): `Strict`, and colloquial forms are errors.
    Official,
    /// Business correspondence (thư công việc, ビジネスメール): wording to avoid with customers
    /// and superiors.
    Business,
}

/// Katakana loanwords written with the final long vowel mark, as recommended by the 1991
/// Cabinet notice 外来語の表記 and followed by JTF and most vendor style guides.
const LONG_VOWEL_TERMS: &[(&str, &str)] = &[
    ("サーバー", "サーバ"),
    ("ユーザー", "ユーザ"),
    ("コンピューター", "コンピュータ"),
    ("ブラウザー", "ブラウザ"),
    ("プリンター", "プリンタ"),
    ("フォルダー", "フォルダ"),
    ("ドライバー", "ドライバ"),
    ("パラメーター", "パラメータ"),
    ("エディター", "エディタ"),
    ("コンパイラー", "コンパイラ"),
    ("プロセッサー", "プロセッサ"),
    ("スキャナー", "スキャナ"),
    ("ルーター", "ルータ"),
    ("モニター", "モニタ"),
    ("インターフェース", "インタフェース"),
];

/// `(expected, pattern, why)` for business correspondence.
const BUSINESS_TERMS: &[(&str, &str, &str)] = &[
    (
        "承知しました",
        "了解しました",
        "社外・目上の相手には「承知しました」が無難です",
    ),
    (
        "承知いたしました",
        "了解いたしました",
        "社外・目上の相手には「承知いたしました」が無難です",
    ),
    (
        "承知しました",
        "了解です",
        "社外・目上の相手には「承知しました」が無難です",
    ),
    (
        "お疲れ様です",
        "ご苦労様です",
        "「ご苦労様」は目上の相手には使いません",
    ),
    (
        "お疲れ様でした",
        "ご苦労様でした",
        "「ご苦労様」は目上の相手には使いません",
    ),
    ("すみません", "すいません", "「すいません」は話し言葉です"),
    (
        "よろしいでしょうか",
        "よろしかったでしょうか",
        "現在の確認には「よろしいでしょうか」を使います",
    ),
    (
        "貴社",
        "御社",
        "書き言葉では「貴社」、「御社」は話し言葉です",
    ),
    (
        "拝見しました",
        "拝見させていただきました",
        "「拝見」は謙譲語なので「させていただく」は不要です",
    ),
    (
        "cảm ơn",
        "cám ơn",
        "trong thư công việc nên viết \"cảm ơn\"",
    ),
];

/// Rules that report colloquial forms rather than mistakes.
pub const COLLOQUIAL_RULES: &[&str] = &[
    "i_nuki",
    "ra_nuki",
    "teencode",
    "ascii_punct",
    "desu_masu_mix",
];

impl Preset {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "strict" => Some(Preset::Strict),
            "casual" => Some(Preset::Casual),
            "technical" => Some(Preset::Technical),
            "official" => Some(Preset::Official),
            "business" => Some(Preset::Business),
            _ => None,
        }
    }

    /// Terminology the preset adds to the `term` rule.
    pub fn terms(self) -> Vec<Term> {
        let term = |expected: &str, pattern: &str, note: &str| Term {
            expected: expected.to_string(),
            patterns: vec![pattern.to_string()],
            note: Some(note.to_string()),
        };
        match self {
            Preset::Technical => LONG_VOWEL_TERMS
                .iter()
                .map(|(e, p)| term(e, p, "技術文書では語尾の長音符号を付けます"))
                .collect(),
            Preset::Business => BUSINESS_TERMS
                .iter()
                .map(|(e, p, why)| term(e, p, why))
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl Config {
    /// Apply a preset underneath the settings already present: explicit severities win.
    pub fn with_preset(mut self, preset: Preset) -> Self {
        match preset {
            Preset::Strict => {
                let mut base: Vec<(String, Severity)> = ADVISORY_RULES
                    .iter()
                    .map(|r| (r.to_string(), Severity::Warning))
                    .collect();
                base.append(&mut self.severity);
                self.severity = base;
            }
            Preset::Casual => self
                .disabled
                .extend(COLLOQUIAL_RULES.iter().map(|r| r.to_string())),
            Preset::Official => {
                let mut base: Vec<(String, Severity)> = COLLOQUIAL_RULES
                    .iter()
                    .map(|r| (r.to_string(), Severity::Error))
                    .collect();
                base.append(&mut self.severity);
                self.severity = base;
                return self.with_preset(Preset::Strict);
            }
            Preset::Technical | Preset::Business => {}
        }
        // The project's own terms come last and are reported for the same text too.
        let mut terms = preset.terms();
        terms.append(&mut self.terms);
        self.terms = terms;
        self
    }
}

/// A lint plus where it came from.
#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static str,
    pub lang: Lang,
    pub severity: Severity,
    pub lint: Lint,
}

pub(crate) fn tag(
    rule: &'static str,
    lints: Vec<Lint>,
) -> impl Iterator<Item = (&'static str, Lint)> {
    lints.into_iter().map(move |l| (rule, l))
}

/// Rules that give advice rather than report mistakes. On real text (the UD treebanks) they
/// fire on many well-formed sentences, so they are `Info` unless configured otherwise and do
/// not fail the exit status.
pub const ADVISORY_RULES: &[&str] = &[
    "sentence_length",
    "max_ten",
    "doubled_joshi",
    "no_chain",
    "doubled_conjunction",
    "double_negative",
    "redundant",
    "redundant_phrase",
    "kana_preferred",
    "okurigana",
];

/// Rules that judge a whole sentence or its surroundings. They are not applied to a phrase
/// quoted inside a line of the other language.
pub const SENTENCE_RULES: &[&str] = &[
    "sentence_capitalization",
    "sentence_length",
    "spacing",
    "max_ten",
    "desu_masu_mix",
    "latin_spacing",
    "ascii_punct",
];

/// Severity of a rule when the configuration does not set one.
pub fn default_severity(rule: &str) -> Severity {
    #[cfg(feature = "ai")]
    if rule == ai::RULE {
        return Severity::Info;
    }
    if ADVISORY_RULES.contains(&rule) {
        Severity::Info
    } else {
        Severity::Warning
    }
}

/// Name of the rule that reports [`Config::terms`].
pub const TERM_RULE: &str = "term";

fn occurrences(src: &[char], needle: &[char]) -> Vec<usize> {
    if needle.is_empty() || needle.len() > src.len() {
        return Vec::new();
    }
    let word = |c: char| c.is_alphanumeric() && c.is_ascii();
    let katakana = |c: char| ('\u{30A1}'..='\u{30FC}').contains(&c);
    (0..=src.len() - needle.len())
        .filter(|&i| src[i..i + needle.len()] == *needle)
        // ASCII words must match whole words: "API" is not found inside "APIs". Likewise a
        // katakana word must end where the needle ends: "ユーザ" is not in "ユーザビリティ".
        .filter(|&i| {
            let end = i + needle.len();
            let last = needle[needle.len() - 1];
            !(word(needle[0]) && i > 0 && word(src[i - 1]))
                && !(word(last) && end < src.len() && word(src[end]))
                && !(katakana(last) && end < src.len() && katakana(src[end]))
        })
        .collect()
}

fn term_lints(src: &[char], terms: &[Term]) -> Vec<Lint> {
    let mut out = Vec::new();
    for t in terms {
        let expected: Vec<char> = t.expected.chars().collect();
        let good = occurrences(src, &expected);
        for p in &t.patterns {
            let pat: Vec<char> = p.chars().collect();
            if pat == expected {
                continue;
            }
            for at in occurrences(src, &pat) {
                let end = at + pat.len();
                // A pattern inside an already correct expected form is fine.
                if good.iter().any(|&g| g <= at && g + expected.len() >= end) {
                    continue;
                }
                let why = t
                    .note
                    .as_deref()
                    .unwrap_or("thuật ngữ dự án / プロジェクト用語");
                out.push(lint(
                    Span::new(at, end),
                    LintKind::WordChoice,
                    format!("“{p}” → “{}” ({why}).", t.expected),
                    vec![Suggestion::ReplaceWith(expected.clone())],
                ));
            }
        }
    }
    out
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

    /// Enable the Vietnamese dictionary rules with a user-supplied word list.
    pub fn with_vi_dictionary(mut self, dictionary: std::sync::Arc<vi::Dictionary>) -> Self {
        self.vi = self.vi.with_dictionary(dictionary);
        self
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

    fn run(
        &self,
        lang: Lang,
        text: &str,
        src: &[char],
    ) -> Result<Vec<(&'static str, Lint)>, String> {
        match lang {
            Lang::Vi => Ok(self.vi.lint_tagged(src)),
            #[cfg(feature = "ja")]
            Lang::Ja => {
                let l = self.ja.get_or_init(|| {
                    let mut l = ja::Linter::new()?;
                    for name in &self.config.disabled {
                        l = l.disable(name);
                    }
                    Ok(l)
                });
                l.as_ref().map_err(Clone::clone)?.lint_tagged(text)
            }
            #[cfg(not(feature = "ja"))]
            Lang::Ja => {
                let _ = text;
                Err("built without the `ja` feature".into())
            }
        }
    }

    /// Lint a document.
    ///
    /// With `lang: None` each paragraph is checked in its own language (paragraphs with no
    /// telltale characters use the document's). Markup, code and URLs are skipped according to
    /// `format`, then inline directives, the word list and severities are applied.
    pub fn check(
        &self,
        text: &str,
        lang: Option<Lang>,
        format: doc::Format,
    ) -> Result<Vec<Finding>, String> {
        self.check_with(text, lang, format, Vec::new())
    }

    /// [`Checker::check`] plus lints from another source (see `ai::findings`). They go
    /// through the same masking, directives, word list and severities; one that overlaps a
    /// rule's finding is dropped, since the rule explains the problem better.
    pub fn check_with(
        &self,
        text: &str,
        lang: Option<Lang>,
        format: doc::Format,
        extra: Vec<(&'static str, Lang, Lint)>,
    ) -> Result<Vec<Finding>, String> {
        let src: Vec<char> = text.chars().collect();
        let mask = doc::mask(&src, format);
        let prose = (0..src.len()).filter(|&i| !mask[i]).map(|i| src[i]);
        let detected = lang.or_else(|| doc::prose_lang(prose));
        // Comments in a code base are often English. Unless something in the file is
        // recognisably Vietnamese or Japanese, there is nothing for these linters to check.
        if detected.is_none() && matches!(format, doc::Format::Code(_)) {
            return Ok(Vec::new());
        }
        let default = detected.unwrap_or(Lang::Vi);
        let paragraphs = doc::units(&src, &mask, format);
        let lang_at = |i: usize| match lang {
            Some(l) => l,
            None => paragraphs
                .iter()
                .find(|p| p.0 <= i && i < p.1.max(p.0 + 1))
                .and_then(|p| p.2)
                .unwrap_or(default),
        };
        // Phrases of the other language inside a line, checked with that language's rules.
        let embedded = match lang {
            Some(_) => Vec::new(),
            None => doc::embedded(&src, &mask, &paragraphs),
        };
        let phrase_at =
            |s: usize, e: usize| embedded.iter().find(|p| p.0 <= s && e <= p.1).map(|p| p.2);
        let needed = |l: Lang| match lang {
            Some(forced) => forced == l,
            None => {
                paragraphs.is_empty() && default == l
                    || paragraphs.iter().any(|p| p.2.unwrap_or(default) == l)
                    || embedded.iter().any(|p| p.2 == l)
            }
        };

        let mut found: Vec<(&'static str, Lang, Lint)> = Vec::new();
        for l in [Lang::Vi, Lang::Ja] {
            if !needed(l) {
                continue;
            }
            // In auto mode a build without Japanese support skips Japanese paragraphs.
            if lang.is_none() && l == Lang::Ja && cfg!(not(feature = "ja")) {
                continue;
            }
            #[cfg_attr(not(feature = "ja"), allow(unused_mut))]
            for (rule, mut lint) in self.run(l, text, &src)? {
                #[cfg(feature = "ja")]
                if self.config.explain_vi
                    && l == Lang::Ja
                    && let Some(why) = ja::explain_vi(rule)
                {
                    lint.message = format!("{}\n{why}", lint.message);
                }
                let own = match phrase_at(lint.span.start, lint.span.end) {
                    Some(phrase) => phrase == l && !SENTENCE_RULES.contains(&rule),
                    None => lang_at(lint.span.start) == l,
                };
                if own {
                    found.push((rule, l, lint));
                }
            }
        }
        let own = found.len();
        for (rule, l, lint) in extra {
            let (s, e) = (lint.span.start, lint.span.end);
            let taken = found[..own]
                .iter()
                .any(|(_, _, f)| f.span.start < e && s < f.span.end);
            if !taken && !self.config.disabled.iter().any(|d| d == rule) {
                found.push((rule, l, lint));
            }
        }
        if !self.config.disabled.iter().any(|d| d == TERM_RULE) {
            for lint in term_lints(&src, &self.config.terms) {
                found.push((TERM_RULE, lang_at(lint.span.start), lint));
            }
        }

        let lines = doc::lines(&src);
        let off = doc::directives(&src);
        let line_of = |i: usize| lines.partition_point(|l| l.0 <= i).saturating_sub(1);
        let protected: Vec<(usize, usize)> = self
            .config
            .words
            .iter()
            .flat_map(|w| {
                let w: Vec<char> = w.chars().collect();
                occurrences(&src, &w)
                    .into_iter()
                    .map(move |i| (i, i + w.len()))
            })
            .collect();

        let mut out: Vec<Finding> = found
            .into_iter()
            .filter(|(rule, _, l)| {
                let (s, e) = (
                    l.span.start,
                    l.span.end.max(l.span.start + 1).min(src.len()),
                );
                !mask[s.min(src.len().saturating_sub(1))..e]
                    .iter()
                    .any(|m| *m)
                    && !off[line_of(s)].covers(rule)
                    && !protected.iter().any(|&(a, b)| a < e && s < b)
            })
            .map(|(rule, lang, lint)| Finding {
                rule,
                lang,
                severity: self
                    .config
                    .severity
                    .iter()
                    .rev()
                    .find(|(r, _)| r == rule)
                    .map(|(_, s)| *s)
                    .unwrap_or_else(|| default_severity(rule)),
                lint,
            })
            .collect();
        out.sort_by_key(|f| (f.lint.span.start, f.lint.span.end));
        Ok(out)
    }

    /// Plain-text lints in `lang` or the detected document language.
    pub fn lint(&self, text: &str, lang: Option<Lang>) -> Result<(Lang, Vec<Lint>), String> {
        let lang = lang.or_else(|| detect_lang(text)).unwrap_or(Lang::Vi);
        let found = self.check(text, Some(lang), doc::Format::Plain)?;
        Ok((lang, found.into_iter().map(|f| f.lint).collect()))
    }
}

/// `text` with the first suggestion of every finding applied.
pub fn fix(text: &str, findings: &[Finding]) -> String {
    let lints: Vec<Lint> = findings.iter().map(|f| f.lint.clone()).collect();
    apply_first_suggestions(text, &lints)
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

    fn rules(text: &str, config: Config, format: doc::Format) -> Vec<&'static str> {
        let found = Checker::new(config).check(text, None, format).unwrap();
        found.into_iter().map(|f| f.rule).collect()
    }

    #[test]
    fn markdown_code_and_links_are_not_linted() {
        let md = "# Hướng dẫn\n\n- Chạy `cargo  build` rồi xem [tài liệu](https://a.vn/x  y).\n\n```\nsai  cuả\n```\n\nSách cuả tôi.\n";
        assert_eq!(
            rules(md, Config::default(), doc::Format::Markdown),
            ["tone_placement"]
        );
        assert!(rules(md, Config::default(), doc::Format::Plain).len() > 1);
    }

    #[test]
    fn directives_words_terms_and_severity() {
        let text = "Sách cuả tôi.\n<!-- fumint-disable-next-line tone_placement -->\nSách cuả anh.\nDùng k8s và Vieetj.\n";
        let config = Config {
            words: vec!["Vieetj".into()],
            terms: vec![Term {
                expected: "Kubernetes".into(),
                patterns: vec!["k8s".into()],
                note: None,
            }],
            severity: vec![("term".into(), Severity::Error)],
            ..Config::default()
        };
        let checker = Checker::new(config);
        let found = checker.check(text, None, doc::Format::Markdown).unwrap();
        let got: Vec<_> = found
            .iter()
            .map(|f| (f.rule, f.severity, f.lint.span.start))
            .collect();
        assert_eq!(
            got,
            [
                ("tone_placement", Severity::Warning, 5),
                ("term", Severity::Error, 82)
            ]
        );
        assert!(fix(text, &found).contains("Dùng Kubernetes và Vieetj."));
    }

    #[test]
    fn code_comments_and_presets() {
        let code = "// Hàm này sữ dụng bộ đệm.\nlet cua  = \"cuả\"; // sách cuả tôi\n";
        let fmt = doc::Format::from_path("a.rs");
        assert_eq!(
            rules(code, Config::default(), fmt),
            ["common_misspellings", "tone_placement"]
        );
        // English-only code has nothing to check.
        assert_eq!(
            rules(
                "// the the quick  fox. jumps\nlet x = 1;\n",
                Config::default(),
                fmt
            ),
            [] as [&str; 0]
        );

        let text = "Dự án tối ưu nhất. Mình ko đi.";
        let severities = |c: Config| -> Vec<(&'static str, Severity)> {
            let found = Checker::new(c)
                .check(text, None, doc::Format::Plain)
                .unwrap();
            found.into_iter().map(|f| (f.rule, f.severity)).collect()
        };
        assert_eq!(
            severities(Config::default()),
            [
                ("redundant_phrase", Severity::Info),
                ("teencode", Severity::Warning)
            ]
        );
        assert_eq!(
            severities(Config::default().with_preset(Preset::Strict))[0].1,
            Severity::Warning
        );
        assert_eq!(
            severities(Config::default().with_preset(Preset::Casual)),
            [("redundant_phrase", Severity::Info)]
        );
    }

    #[cfg(feature = "ja")]
    #[test]
    fn adjacent_lines_in_different_languages() {
        // An e-mail body: no blank line between the Vietnamese and the Japanese part.
        let text = "Chào anh,\nNhóm đã sữ dụng bản mới ở Hà Nội và hoàn thành kế hoạch đúng hạn.\n朝ご飯を食べれる。\n";
        let found = Checker::new(Config::default())
            .check(text, None, doc::Format::Plain)
            .unwrap();
        let got: Vec<_> = found.iter().map(|f| (f.lang, f.rule)).collect();
        assert_eq!(
            got,
            [(Lang::Vi, "common_misspellings"), (Lang::Ja, "ra_nuki")]
        );
    }

    #[cfg(feature = "ja")]
    #[test]
    fn markup_formats_detect_language_per_line() {
        let tex = "\\section{Giới thiệu}\nMô hình sữ dụng cơ chế chú ý.\n\\section{日本語の節}\n朝ご飯を食べれる。\n";
        let found = Checker::new(Config::default())
            .check(tex, None, doc::Format::Latex)
            .unwrap();
        let got: Vec<_> = found.iter().map(|f| (f.lang, f.rule)).collect();
        assert_eq!(
            got,
            [(Lang::Vi, "common_misspellings"), (Lang::Ja, "ra_nuki")]
        );
    }

    #[test]
    fn term_is_not_reported_inside_the_expected_form() {
        let terms = vec![Term {
            expected: "サーバー".into(),
            patterns: vec!["サーバ".into()],
            note: None,
        }];
        let src: Vec<char> = "サーバーとサーバ".chars().collect();
        let l = term_lints(&src, &terms);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].span, Span::new(5, 8));
        // A katakana pattern is not found at the start of a longer katakana word.
        let terms = Preset::Technical.terms();
        let hits = |t: &str| term_lints(&t.chars().collect::<Vec<_>>(), &terms).len();
        assert_eq!(hits("ユーザビリティを高める。"), 0);
        assert_eq!(hits("ユーザが増えた。ユーザーも増えた。"), 1);
    }

    #[cfg(feature = "ja")]
    #[test]
    fn each_paragraph_is_checked_in_its_own_language() {
        let text = "Sách cuả tôi.\n\n朝ご飯を食べれる。\n";
        let found = Checker::new(Config::default())
            .check(text, None, doc::Format::Plain)
            .unwrap();
        let got: Vec<_> = found.iter().map(|f| (f.lang, f.rule)).collect();
        assert_eq!(got, [(Lang::Vi, "tone_placement"), (Lang::Ja, "ra_nuki")]);
    }
    #[cfg(feature = "ja")]
    #[test]
    fn checks_phrases_of_the_other_language_inside_a_line() {
        let rules = |text: &str| -> Vec<(&'static str, Lang)> {
            Checker::new(Config::default())
                .check(text, None, doc::Format::Plain)
                .unwrap()
                .into_iter()
                .map(|f| (f.rule, f.lang))
                .collect()
        };
        // A Japanese quotation in a Vietnamese sentence.
        assert_eq!(
            rules(
                "Anh ấy nói 「資料を見れます」 nhưng tôi không biết ngành đó có kịp hay không.\n"
            ),
            [("ra_nuki", Lang::Ja)]
        );
        // Vietnamese words in a Japanese sentence; its ASCII is not Japanese punctuation.
        assert_eq!(
            rules("田中さんは「tôi ko biết, thật đấy」と言って、資料を見ましたと答えた。\n"),
            [("teencode", Lang::Vi)]
        );
        // A single quoted word is left alone.
        assert!(rules("Tôi rất thích món すし của quán này.\n").is_empty());
    }

    #[cfg(feature = "ja")]
    #[test]
    fn domain_presets() {
        let text = "了解しました。サーバを見れます。\nEm cám ơn anh, em ko đi.\n";
        let got = |p: Preset| -> Vec<(&'static str, Severity)> {
            Checker::new(Config::default().with_preset(p))
                .check(text, None, doc::Format::Plain)
                .unwrap()
                .into_iter()
                .map(|f| (f.rule, f.severity))
                .collect()
        };
        use Severity::{Error, Warning};
        assert_eq!(
            got(Preset::Business),
            [
                ("term", Warning),
                ("ra_nuki", Warning),
                ("term", Warning),
                ("teencode", Warning)
            ]
        );
        assert_eq!(
            got(Preset::Technical),
            [
                ("term", Warning),
                ("ra_nuki", Warning),
                ("teencode", Warning)
            ]
        );
        assert_eq!(
            got(Preset::Official),
            [("ra_nuki", Error), ("teencode", Error)]
        );
        // The project's own severity still wins over the preset.
        let config = Config {
            severity: vec![("teencode".into(), Severity::Info)],
            ..Config::default()
        }
        .with_preset(Preset::Official);
        let found = Checker::new(config)
            .check(text, None, doc::Format::Plain)
            .unwrap();
        assert_eq!(found.last().unwrap().severity, Severity::Info);
    }
}
