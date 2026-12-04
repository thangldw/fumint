//! Japanese lint rules.
//!
//! Japanese has no word boundaries, so rules that depend on grammar run on Lindera (IPADIC)
//! morphemes. Rules about punctuation, character width and spelling variants work on characters.

use std::collections::HashSet;

use lindera::analysis::tokenizer::Tokenizer;
use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use regex::Regex;
use unicode_normalization::UnicodeNormalization;

use crate::{Lint, LintKind, RuleInfo, Span, Suggestion, lint};

pub const RULES: &[RuleInfo] = &[
    RuleInfo {
        name: "ra_nuki",
        description: "ら抜き言葉（食べれる→食べられる）を検出します。",
    },
    RuleInfo {
        name: "double_particle",
        description: "同じ助詞の連続（がが、をを等）を検出します。",
    },
    RuleInfo {
        name: "double_keigo",
        description: "二重敬語（お読みになられる等）を検出します。",
    },
    RuleInfo {
        name: "desu_masu_mix",
        description: "「です・ます」調と「である」調の混在を検出します。",
    },
    RuleInfo {
        name: "ascii_punct",
        description: "日本語の文中で半角の , . ! ? が使われている箇所を検出します。",
    },
    RuleInfo {
        name: "sentence_length",
        description: "100文字を超える長い文を検出します。",
    },
    RuleInfo {
        name: "max_ten",
        description: "一文中の読点「、」が4つ以上の箇所を検出します。",
    },
    RuleInfo {
        name: "fullwidth_alnum",
        description: "全角の英数字を半角にするよう提案します。",
    },
    RuleInfo {
        name: "halfwidth_kana",
        description: "半角カナを全角にするよう提案します。",
    },
    RuleInfo {
        name: "variant_spelling",
        description: "同一文書内の長音有無などの表記ゆれ（サーバー/サーバ）を検出します。",
    },
];

/// One morpheme with char-based span and the IPADIC fields the rules need.
#[derive(Debug, Clone)]
pub struct Morph {
    pub span: Span<char>,
    pub surface: String,
    pub pos: String,
    pub pos1: String,
    pub ctype: String,
    pub cform: String,
    pub base: String,
}

fn analyze(tokenizer: &Tokenizer, text: &str) -> Result<Vec<Morph>, String> {
    // Lindera reports byte offsets; Harper spans are char offsets.
    let mut byte_to_char = vec![0usize; text.len() + 1];
    let mut n = 0;
    for (bi, ch) in text.char_indices() {
        for k in 0..ch.len_utf8() {
            byte_to_char[bi + k] = n;
        }
        n += 1;
    }
    byte_to_char[text.len()] = n;

    let mut tokens = tokenizer.tokenize(text).map_err(|e| e.to_string())?;
    Ok(tokens
        .iter_mut()
        .map(|t| {
            // IPADIC: pos, pos1, pos2, pos3, conjugation type, conjugation form, base, ...
            let d: Vec<String> = t.details().iter().map(|s| s.to_string()).collect();
            let get = |i: usize| d.get(i).cloned().unwrap_or_default();
            Morph {
                span: Span::new(byte_to_char[t.byte_start], byte_to_char[t.byte_end]),
                surface: t.surface.to_string(),
                pos: get(0),
                pos1: get(1),
                ctype: get(4),
                cform: get(5),
                base: get(6),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------------------------
// Morpheme rules
// ---------------------------------------------------------------------------------------------

fn rule_ra_nuki(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    for pair in morphs.windows(2) {
        let [verb, suffix] = pair else { continue };
        let ichidan_like = verb.ctype == "一段" || verb.ctype.starts_with("カ変");
        if verb.pos == "動詞"
            && verb.pos1 == "自立"
            && ichidan_like
            && verb.cform == "未然形"
            && suffix.pos == "動詞"
            && suffix.pos1 == "接尾"
            && suffix.base == "れる"
            && suffix.surface.starts_with('れ')
        {
            out.push(lint(
                Span::new(suffix.span.start, suffix.span.start + 1),
                LintKind::Grammar,
                format!(
                    "ら抜き言葉です。「{}{}」ではなく「{}ら{}」としてください。",
                    verb.surface, suffix.surface, verb.surface, suffix.surface
                ),
                vec![Suggestion::ReplaceWith("られ".chars().collect())],
            ));
        }
    }
    // IPADIC stores 見れる and 来れる as lexical verbs instead of splitting them, so they need
    // their own check. Real verbs ending in れる (忘れる, 疲れる...) have other bases.
    for m in morphs {
        let stem = match m.base.as_str() {
            "見れる" => "見",
            "来れる" => "来",
            _ => continue,
        };
        if m.pos == "動詞" && m.surface.starts_with(&format!("{stem}れ")) {
            let at = m.span.start + stem.chars().count();
            out.push(lint(
                Span::new(at, at + 1),
                LintKind::Grammar,
                format!(
                    "ら抜き言葉です。「{}」ではなく「{stem}ら{}」としてください。",
                    m.surface,
                    &m.surface[stem.len()..]
                ),
                vec![Suggestion::ReplaceWith("られ".chars().collect())],
            ));
        }
    }
    out
}

fn rule_double_particle(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    for pair in morphs.windows(2) {
        let [a, b] = pair else { continue };
        if a.pos == "助詞"
            && b.pos == "助詞"
            && a.surface == b.surface
            && a.span.end == b.span.start
        {
            out.push(lint(
                b.span,
                LintKind::Repetition,
                format!("助詞「{}」が連続しています。", b.surface),
                vec![Suggestion::Remove],
            ));
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Polite,
    Plain,
}

/// Classify a sentence by its ending. Only unambiguous endings count: です/ます versus だ/である.
fn classify(sentence: &[&Morph]) -> Option<(Style, Span<char>)> {
    let mut end = sentence.len();
    while end > 0 {
        let m = sentence[end - 1];
        if m.pos == "記号" || (m.pos == "助詞" && m.pos1 == "終助詞") {
            end -= 1;
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    let tail = &sentence[end.saturating_sub(3)..end];
    let last_end = sentence[end - 1].span.end;
    let find = |bases: &[&str]| {
        tail.iter()
            .find(|m| m.pos == "助動詞" && bases.contains(&m.base.as_str()))
            .map(|m| Span::new(m.span.start, last_end))
    };
    // Polite wins: ではありません and でした contain だ-family morphemes too.
    if let Some(span) = find(&["です", "ます"]) {
        return Some((Style::Polite, span));
    }
    find(&["だ", "ある"]).map(|span| (Style::Plain, span))
}

fn rule_desu_masu_mix(morphs: &[Morph]) -> Vec<Lint> {
    let mut sentences: Vec<Vec<&Morph>> = vec![Vec::new()];
    let mut depth = 0usize;
    for m in morphs {
        match m.surface.as_str() {
            "「" | "『" => {
                depth += 1;
                continue;
            }
            "」" | "』" => {
                depth = depth.saturating_sub(1);
                continue;
            }
            _ => {}
        }
        // Quoted speech has its own register.
        if depth > 0 {
            continue;
        }
        sentences.last_mut().unwrap().push(m);
        if matches!(m.surface.as_str(), "。" | "！" | "？" | "!" | "?" | "\n") {
            sentences.push(Vec::new());
        }
    }
    let classified: Vec<(Style, Span<char>)> =
        sentences.iter().filter_map(|s| classify(s)).collect();
    let polite = classified
        .iter()
        .filter(|(s, _)| *s == Style::Polite)
        .count();
    let plain = classified.len() - polite;
    if polite == 0 || plain == 0 {
        return Vec::new();
    }
    // Ties go to whichever style the text started with.
    let dominant = if polite != plain {
        if polite > plain {
            Style::Polite
        } else {
            Style::Plain
        }
    } else {
        classified[0].0
    };
    classified
        .into_iter()
        .filter(|(s, _)| *s != dominant)
        .map(|(s, span)| {
            let msg = match s {
                Style::Plain => "「です・ます」調の文章に「である」調が混在しています。",
                Style::Polite => "「である」調の文章に「です・ます」調が混在しています。",
            };
            lint(span, LintKind::Style, msg, vec![])
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Double keigo (surface patterns; the fixed forms are closed lists)
// ---------------------------------------------------------------------------------------------

struct KeigoRules {
    // お/ご + stem + になられ + ending
    ni_nar: Regex,
    // Verbs whose honorific form is already a verb, + られ + ending
    verb: Regex,
}

impl KeigoRules {
    fn new() -> Self {
        Self {
            ni_nar: Regex::new(
                r"(?P<p>[おご])(?P<s>[\p{Han}\p{Hiragana}]{1,6}?)になられ(?P<e>る|ます|ました|ません|た|て|ない|れば)",
            )
            .expect("valid regex"),
            verb: Regex::new(
                r"(?P<k>おっしゃ|いらっしゃ|なさ|くださ|召し上が)られ(?P<e>る|ます|ました|ません|た|て|ない)",
            )
            .expect("valid regex"),
        }
    }
}

fn keigo_ending(e: &str, masu_stem: &str) -> String {
    match e {
        "る" => "る".into(),
        "ます" => format!("{masu_stem}ます"),
        "ました" => format!("{masu_stem}ました"),
        "ません" => format!("{masu_stem}ません"),
        "た" => "った".into(),
        "て" => "って".into(),
        "ない" => "らない".into(),
        other => other.to_string(),
    }
}

fn rule_double_keigo(src: &[char], rules: &KeigoRules) -> Vec<Lint> {
    let text: String = src.iter().collect();
    let to_char = |byte: usize| text[..byte].chars().count();
    let mut out = Vec::new();
    let mut push = |m: regex::Match, fixed: String| {
        out.push(lint(
            Span::new(to_char(m.start()), to_char(m.end())),
            LintKind::Usage,
            format!("二重敬語です。「{fixed}」のように敬語表現を一つにしてください。"),
            vec![Suggestion::ReplaceWith(fixed.chars().collect())],
        ));
    };
    for c in rules.ni_nar.captures_iter(&text) {
        let e = &c["e"];
        // お読みになられれば -> お読みになれば
        let tail = if e == "れば" {
            "れば".to_string()
        } else {
            keigo_ending(e, "り")
        };
        push(
            c.get(0).unwrap(),
            format!("{}{}にな{}", &c["p"], &c["s"], tail),
        );
    }
    for c in rules.verb.captures_iter(&text) {
        let k = &c["k"];
        // おっしゃいます, いらっしゃいます, なさいます, くださいます are irregular.
        let masu_stem = if k == "召し上が" { "り" } else { "い" };
        push(
            c.get(0).unwrap(),
            format!("{}{}", k, keigo_ending(&c["e"], masu_stem)),
        );
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Character rules
// ---------------------------------------------------------------------------------------------

fn is_japanese(c: char) -> bool {
    ('\u{3040}'..='\u{30FF}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{FF66}'..='\u{FF9F}').contains(&c)
        || c == '々'
}

fn rule_ascii_punct(src: &[char]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (i, &c) in src.iter().enumerate() {
        if !matches!(c, ',' | '.' | '!' | '?') {
            continue;
        }
        let prev = i.checked_sub(1).map(|j| src[j]);
        let next = src.get(i + 1).copied();
        if !prev.is_some_and(is_japanese) {
            continue;
        }
        // "..." and "ファイル.txt" are not sentence punctuation.
        if next == Some(c) || !next.is_none_or(|n| n.is_whitespace() || is_japanese(n)) {
            continue;
        }
        let (to, name) = match c {
            ',' => ('、', "読点"),
            '.' => ('。', "句点"),
            '!' => ('！', "感嘆符"),
            _ => ('？', "疑問符"),
        };
        out.push(lint(
            Span::new(i, i + 1),
            LintKind::Punctuation,
            format!("日本語の文章では全角の{name}「{to}」を使用してください。"),
            vec![Suggestion::ReplaceWith(vec![to])],
        ));
    }
    out
}

const MAX_SENTENCE: usize = 100;
const MAX_TEN: usize = 3;

/// Sentences split on 。！？ and newlines, without surrounding whitespace.
fn sentences(src: &[char]) -> Vec<Span<char>> {
    let mut out: Vec<Span<char>> = Vec::new();
    let mut start = 0;
    for (i, &c) in src.iter().enumerate() {
        let end = match c {
            '。' | '！' | '？' => i + 1,
            '\n' => i,
            _ => continue,
        };
        out.push(Span::new(start, end));
        start = i + 1;
    }
    out.push(Span::new(start, src.len()));
    out.into_iter()
        .filter_map(|s| {
            let mut a = s.start;
            let mut b = s.end;
            while a < b && src[a].is_whitespace() {
                a += 1;
            }
            while b > a && src[b - 1].is_whitespace() {
                b -= 1;
            }
            (b > a && src[a..b].iter().any(|&c| is_japanese(c))).then(|| Span::new(a, b))
        })
        .collect()
}

fn rule_sentence_length(src: &[char]) -> Vec<Lint> {
    sentences(src)
        .into_iter()
        .filter(|s| s.end - s.start > MAX_SENTENCE)
        .map(|s| {
            lint(
                s,
                LintKind::Readability,
                format!(
                    "一文が{}文字あります（目安は{MAX_SENTENCE}文字以内）。文を分けてください。",
                    s.end - s.start
                ),
                Vec::new(),
            )
        })
        .collect()
}

fn rule_max_ten(src: &[char]) -> Vec<Lint> {
    let mut out = Vec::new();
    for s in sentences(src) {
        let tens: Vec<usize> = (s.start..s.end).filter(|&i| src[i] == '、').collect();
        if tens.len() > MAX_TEN {
            let at = tens[MAX_TEN];
            out.push(lint(
                Span::new(at, at + 1),
                LintKind::Readability,
                format!(
                    "一文に読点「、」が{}つあります（目安は{MAX_TEN}つまで）。",
                    tens.len()
                ),
                Vec::new(),
            ));
        }
    }
    out
}

fn runs(src: &[char], pred: impl Fn(char) -> bool) -> Vec<Span<char>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < src.len() {
        if pred(src[i]) {
            let s = i;
            while i < src.len() && pred(src[i]) {
                i += 1;
            }
            out.push(Span::new(s, i));
        } else {
            i += 1;
        }
    }
    out
}

fn rule_fullwidth_alnum(src: &[char]) -> Vec<Lint> {
    let is_fw = |c: char| {
        ('\u{FF21}'..='\u{FF3A}').contains(&c)
            || ('\u{FF41}'..='\u{FF5A}').contains(&c)
            || ('\u{FF10}'..='\u{FF19}').contains(&c)
    };
    runs(src, is_fw)
        .into_iter()
        .map(|span| {
            let ascii: Vec<char> = src[span.start..span.end]
                .iter()
                .filter_map(|&c| char::from_u32(c as u32 - 0xFEE0))
                .collect();
            lint(
                span,
                LintKind::Formatting,
                "全角の英数字は半角にしてください。",
                vec![Suggestion::ReplaceWith(ascii)],
            )
        })
        .collect()
}

fn rule_halfwidth_kana(src: &[char]) -> Vec<Lint> {
    runs(src, |c| ('\u{FF61}'..='\u{FF9F}').contains(&c))
        .into_iter()
        .map(|span| {
            let full: Vec<char> = src[span.start..span.end].iter().copied().nfkc().collect();
            lint(
                span,
                LintKind::Formatting,
                "半角カナは全角カナにしてください。",
                vec![Suggestion::ReplaceWith(full)],
            )
        })
        .collect()
}

// (long form with ー, short form). Both are accepted Japanese; only mixing in one text is flagged.
const VARIANTS: &[(&str, &str)] = &[
    ("サーバー", "サーバ"),
    ("ユーザー", "ユーザ"),
    ("コンピューター", "コンピュータ"),
    ("ブラウザー", "ブラウザ"),
    ("プリンター", "プリンタ"),
    ("ドライバー", "ドライバ"),
    ("パラメーター", "パラメータ"),
    ("エディター", "エディタ"),
    ("フォルダー", "フォルダ"),
    ("メモリー", "メモリ"),
    ("ディレクトリー", "ディレクトリ"),
    ("セキュリティー", "セキュリティ"),
    ("プロバイダー", "プロバイダ"),
    ("スキャナー", "スキャナ"),
    ("マネージャー", "マネージャ"),
    ("ルーター", "ルータ"),
    ("カテゴリー", "カテゴリ"),
    ("ジェネレーター", "ジェネレータ"),
    ("インターフェース", "インタフェース"),
];

fn is_katakana(c: char) -> bool {
    ('\u{30A0}'..='\u{30FF}').contains(&c)
}

fn find_all(src: &[char], needle: &[char], reject_next: impl Fn(char) -> bool) -> Vec<Span<char>> {
    let mut out = Vec::new();
    if needle.is_empty() || src.len() < needle.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= src.len() {
        if src[i..i + needle.len()] == *needle
            && !src.get(i + needle.len()).is_some_and(|&c| reject_next(c))
        {
            out.push(Span::new(i, i + needle.len()));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

fn rule_variant_spelling(src: &[char]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (long, short) in VARIANTS {
        let l: Vec<char> = long.chars().collect();
        let s: Vec<char> = short.chars().collect();
        let longs = find_all(src, &l, |_| false);
        // サーバ is a prefix of サーバー and of サーバント: only count it when it stands alone.
        let shorts = find_all(src, &s, |c| c == 'ー' || is_katakana(c));
        if longs.is_empty() || shorts.is_empty() {
            continue;
        }
        // Ties flag the short form.
        let keep_long = longs.len() >= shorts.len();
        let (minority, to, from) = if keep_long {
            (shorts, *long, *short)
        } else {
            (longs, *short, *long)
        };
        for span in minority {
            out.push(lint(
                span,
                LintKind::Style,
                format!("表記ゆれ：「{long}」と「{short}」が混在しています。「{from}」を「{to}」に統一してください。"),
                vec![Suggestion::ReplaceWith(to.chars().collect())],
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Linter
// ---------------------------------------------------------------------------------------------

pub struct Linter {
    tokenizer: Tokenizer,
    keigo: KeigoRules,
    disabled: HashSet<&'static str>,
}

impl Linter {
    /// Loads the embedded IPADIC dictionary.
    pub fn new() -> Result<Self, String> {
        let dictionary = load_dictionary("embedded://ipadic").map_err(|e| e.to_string())?;
        let segmenter = Segmenter::new(Mode::Normal, dictionary, None);
        Ok(Self {
            tokenizer: Tokenizer::new(segmenter),
            keigo: KeigoRules::new(),
            disabled: HashSet::new(),
        })
    }

    /// Turn a rule off by its [`RULES`] name. Unknown names are ignored.
    pub fn disable(mut self, name: &str) -> Self {
        if let Some(r) = RULES.iter().find(|r| r.name == name) {
            self.disabled.insert(r.name);
        }
        self
    }

    pub fn rules() -> &'static [RuleInfo] {
        RULES
    }

    /// Morphological analysis, exposed for debugging rules.
    pub fn analyze(&self, text: &str) -> Result<Vec<Morph>, String> {
        analyze(&self.tokenizer, text)
    }

    pub fn lint(&self, text: &str) -> Result<Vec<Lint>, String> {
        Ok(self
            .lint_tagged(text)?
            .into_iter()
            .map(|(_, l)| l)
            .collect())
    }

    /// Lints paired with the name of the rule that produced them.
    pub fn lint_tagged(&self, text: &str) -> Result<Vec<(&'static str, Lint)>, String> {
        let tag = crate::tag;
        let src: Vec<char> = text.chars().collect();
        let on = |n: &str| !self.disabled.contains(n);
        let needs_morphs = on("ra_nuki") || on("double_particle") || on("desu_masu_mix");
        let morphs = if needs_morphs {
            analyze(&self.tokenizer, text)?
        } else {
            Vec::new()
        };
        let mut out = Vec::new();
        if on("ra_nuki") {
            out.extend(tag("ra_nuki", rule_ra_nuki(&morphs)));
        }
        if on("double_particle") {
            out.extend(tag("double_particle", rule_double_particle(&morphs)));
        }
        if on("double_keigo") {
            out.extend(tag("double_keigo", rule_double_keigo(&src, &self.keigo)));
        }
        if on("desu_masu_mix") {
            out.extend(tag("desu_masu_mix", rule_desu_masu_mix(&morphs)));
        }
        if on("ascii_punct") {
            out.extend(tag("ascii_punct", rule_ascii_punct(&src)));
        }
        if on("sentence_length") {
            out.extend(tag("sentence_length", rule_sentence_length(&src)));
        }
        if on("max_ten") {
            out.extend(tag("max_ten", rule_max_ten(&src)));
        }
        if on("fullwidth_alnum") {
            out.extend(tag("fullwidth_alnum", rule_fullwidth_alnum(&src)));
        }
        if on("halfwidth_kana") {
            out.extend(tag("halfwidth_kana", rule_halfwidth_kana(&src)));
        }
        if on("variant_spelling") {
            out.extend(tag("variant_spelling", rule_variant_spelling(&src)));
        }
        out.sort_by_key(|(_, l)| (l.span.start, l.span.end));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use crate::apply_first_suggestions;

    fn linter() -> &'static Linter {
        static L: OnceLock<Linter> = OnceLock::new();
        L.get_or_init(|| Linter::new().expect("embedded dictionary"))
    }

    fn lints(text: &str) -> Vec<Lint> {
        linter().lint(text).unwrap()
    }

    fn fixed(text: &str) -> String {
        apply_first_suggestions(text, &lints(text))
    }

    #[test]
    fn clean_japanese_has_no_lints() {
        for t in [
            "私は日本語を勉強しています。毎日少しずつ進めています。",
            "この関数は文字列を受け取り、結果を返す。呼び出し側で検証する。",
            "先生がお読みになる本は、とても古いです。",
            "彼は「明日行くよ。」と言いました。",
            "食べられる。見られる。来られる。起きられる。",
        ] {
            assert_eq!(lints(t).len(), 0, "unexpected lints in: {t}");
        }
    }

    #[test]
    fn ra_nuki() {
        assert_eq!(fixed("朝ごはんが食べれる。"), "朝ごはんが食べられる。");
        assert_eq!(fixed("一人で寝れない。"), "一人で寝られない。");
        assert_eq!(fixed("ここからなら見れた。"), "ここからなら見られた。");
        assert_eq!(fixed("明日は来れます。"), "明日は来られます。");
        // Conditional and lexical -れる verbs are fine.
        assert_eq!(
            lints("食べれば分かる。忘れる。疲れた。遅れる。見れば分かる。来れば分かる。").len(),
            0
        );
        assert_eq!(
            fixed("見れる。見れない。見れて、見れます。"),
            "見られる。見られない。見られて、見られます。"
        );
        // Godan potential/passive is not ra-nuki.
        assert_eq!(lints("書かれる。読まれる。行ける。").len(), 0);
    }

    #[test]
    fn double_particle() {
        assert_eq!(fixed("私がが行く。"), "私が行く。");
        assert_eq!(lints("私が行き、彼が来る。").len(), 0);
    }

    #[test]
    fn double_keigo() {
        assert_eq!(fixed("先生がお読みになられる。"), "先生がお読みになる。");
        assert_eq!(
            fixed("部長がお越しになられました。"),
            "部長がお越しになりました。"
        );
        assert_eq!(fixed("社長がおっしゃられた。"), "社長がおっしゃった。");
        assert_eq!(fixed("おっしゃられます。"), "おっしゃいます。");
        assert_eq!(fixed("召し上がられますか。"), "召し上がりますか。");
        assert_eq!(fixed("ご覧になられる。"), "ご覧になる。");
        assert_eq!(
            fixed("お読みになられれば分かる。"),
            "お読みになれば分かる。"
        );
        assert_eq!(
            lints("先生がおっしゃる。お読みになる。召し上がる。").len(),
            0
        );
    }

    #[test]
    fn desu_masu_mix() {
        let l = lints("今日は晴れです。明日は雨である。明後日は曇りです。");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].lint_kind, LintKind::Style);
        let text = "今日は晴れです。明日は雨である。明後日は曇りです。";
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(l[0].get_str(&chars), "である");
        // Plain-majority text flags the polite sentence.
        let t2 = "これは本である。それは机である。あれは椅子です。";
        let l2 = lints(t2);
        assert_eq!(l2.len(), 1);
        let c2: Vec<char> = t2.chars().collect();
        assert_eq!(l2[0].get_str(&c2), "です");
        // One style throughout is fine; quoted speech and polite negation do not count.
        assert_eq!(lints("これは本です。ではありません。それでした。").len(), 0);
        assert_eq!(
            lints("彼は「行きます。」と言った。それは本である。").len(),
            0
        );
    }

    #[test]
    fn ascii_punct_and_widths() {
        assert_eq!(fixed("今日は晴れ,明日は雨."), "今日は晴れ、明日は雨。");
        assert_eq!(lints("ファイル.txtを開く。v1.2を使う。").len(), 0);
        assert_eq!(fixed("本当ですか?すごい!"), "本当ですか？すごい！");
        assert_eq!(lints("Hello! 今日は?! のような英文は対象外。").len(), 0);
        assert_eq!(fixed("ＡＢＣ１２３を使う。"), "ABC123を使う。");
        assert_eq!(fixed("ﾊﾟｿｺﾝを使う。"), "パソコンを使う。");
    }

    #[test]
    fn long_sentences_and_many_commas() {
        let long = "あ".repeat(101) + "。";
        let l = lints(&long);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].span, Span::new(0, 102));
        assert_eq!(lints(&("い".repeat(99) + "。")).len(), 0);
        let ten = "今日は、晴れで、風も、強く、寒い。";
        let l = lints(ten);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].get_str(&ten.chars().collect::<Vec<_>>()), "、");
        assert_eq!(lints("今日は、晴れで、風も、強い。").len(), 0);
    }

    #[test]
    fn variant_spelling_only_when_mixed() {
        // Consistent use of either form is accepted.
        assert_eq!(lints("サーバーとサーバーを管理する。").len(), 0);
        assert_eq!(lints("サーバとサーバを管理する。").len(), 0);
        assert_eq!(
            fixed("サーバーを再起動し、サーバーを確認し、サーバに接続する。"),
            "サーバーを再起動し、サーバーを確認し、サーバーに接続する。"
        );
        // サーバント and サーバー are not variants of each other.
        assert_eq!(lints("サーバーとサーバントを使う。").len(), 0);
    }

    #[test]
    fn spans_are_char_offsets() {
        let text = "😀 食べれる";
        let l = lints(text);
        assert_eq!(l.len(), 1);
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(l[0].get_str(&chars), "れ");
    }

    #[test]
    fn rules_can_be_disabled() {
        let l = Linter::new().unwrap().disable("ra_nuki").disable("nope");
        assert_eq!(l.lint("食べれる。").unwrap().len(), 0);
        assert_eq!(Linter::rules().len(), 10);
    }
}
