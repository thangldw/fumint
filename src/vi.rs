//! Vietnamese lint rules.
//!
//! Vietnamese puts spaces between syllables, so a whitespace tokenizer already yields syllables.
//! The set of valid syllables is closed, so most checks are structural and need no dictionary.
//! Rules that could misfire on foreign words only run on words that carry a letter specific to
//! Vietnamese (ă â ê ô ơ ư đ or a tone mark).

use std::collections::HashSet;

use unicode_normalization::{UnicodeNormalization, is_nfc};

use crate::{Lint, LintKind, RuleInfo, Span, Suggestion, lint};

const GRAVE: char = '\u{0300}';
const ACUTE: char = '\u{0301}';
const TILDE: char = '\u{0303}';
const HOOK: char = '\u{0309}';
const DOT_BELOW: char = '\u{0323}';
const TONES: [char; 5] = [GRAVE, ACUTE, TILDE, HOOK, DOT_BELOW];

pub const RULES: &[RuleInfo] = &[
    RuleInfo {
        name: "nfc",
        description: "Flags decomposed (NFD) diacritics; text should be Unicode NFC.",
    },
    RuleInfo {
        name: "tone_style",
        description: "Flags inconsistent tone placement in open syllables: hòa/hoà, thủy/thuỷ.",
    },
    RuleInfo {
        name: "tone_placement",
        description: "Flags a tone mark on the wrong vowel, such as 'cuả' for 'của'.",
    },
    RuleInfo {
        name: "invalid_tone",
        description: "Flags syllables with two tone marks, or ending in c/ch/p/t without sắc or nặng.",
    },
    RuleInfo {
        name: "spelling_agreement",
        description: "Flags c/k, g/gh and ng/ngh used against the vowel that follows.",
    },
    RuleInfo {
        name: "telex_residue",
        description: "Flags unconverted Telex input such as 'ddi' or 'Vieetj'.",
    },
    RuleInfo {
        name: "spacing",
        description: "Flags double spaces, space before punctuation and missing space after it.",
    },
    RuleInfo {
        name: "repeated_punct",
        description: "Flags doubled punctuation such as ',,' or '!!' (the ellipsis '...' is allowed).",
    },
    RuleInfo {
        name: "repeated_word",
        description: "Flags a repeated function word such as 'và và'.",
    },
    RuleInfo {
        name: "sentence_capitalization",
        description: "Flags a lowercase letter at the start of a sentence.",
    },
    RuleInfo {
        name: "common_misspellings",
        description: "Flags a curated list of frequent misspellings such as 'xử dụng'.",
    },
];

/// Where the tone mark sits in open syllables whose nucleus is `oa`, `oe` or `uy`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ToneStyle {
    /// Follow whichever style the document uses more; flag the minority.
    #[default]
    Auto,
    /// hòa, thủy
    Old,
    /// hoà, thuỷ
    New,
}

// ---------------------------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Word,
    Space,
    Newline,
    Punct,
}

#[derive(Clone, Copy, Debug)]
struct Tok {
    start: usize,
    end: usize,
    kind: Kind,
}

fn is_combining(c: char) -> bool {
    ('\u{0300}'..='\u{036F}').contains(&c)
}

// Combining marks count as word characters so decomposed (NFD) text stays in one token.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || is_combining(c)
}

fn tokenize(src: &[char]) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < src.len() {
        let c = src[i];
        let kind = if is_word_char(c) {
            Kind::Word
        } else if c == '\n' || c == '\r' {
            Kind::Newline
        } else if c.is_whitespace() {
            Kind::Space
        } else {
            Kind::Punct
        };
        let mut j = i + 1;
        if kind != Kind::Punct {
            while j < src.len() {
                let d = src[j];
                let same = match kind {
                    Kind::Word => is_word_char(d),
                    Kind::Newline => d == '\n' || d == '\r',
                    Kind::Space => d.is_whitespace() && d != '\n' && d != '\r',
                    Kind::Punct => false,
                };
                if !same {
                    break;
                }
                j += 1;
            }
        }
        out.push(Tok {
            start: i,
            end: j,
            kind,
        });
        i = j;
    }
    out
}

/// NFC words only. Words that are not NFC are left to the `nfc` rule so fixes never overlap.
fn words<'a>(src: &'a [char], toks: &'a [Tok]) -> impl Iterator<Item = (Span<char>, &'a [char])> {
    toks.iter()
        .filter(|t| t.kind == Kind::Word)
        .filter_map(move |t| {
            let w = &src[t.start..t.end];
            let s: String = w.iter().collect();
            is_nfc(&s).then_some((Span::new(t.start, t.end), w))
        })
}

// ---------------------------------------------------------------------------------------------
// Letter helpers
// ---------------------------------------------------------------------------------------------

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Splits a precomposed char into its toneless NFC form and its tone mark.
fn split_tone(c: char) -> (char, Option<char>) {
    let mut tone = None;
    let rest: Vec<char> = std::iter::once(c)
        .nfd()
        .filter(|m| {
            if TONES.contains(m) {
                tone = Some(*m);
                false
            } else {
                true
            }
        })
        .nfc()
        .collect();
    match rest.as_slice() {
        [b] => (*b, tone),
        _ => (c, None),
    }
}

fn with_tone(base: char, tone: Option<char>) -> char {
    let Some(t) = tone else { return base };
    let v: Vec<char> = [base, t].into_iter().nfc().collect();
    match v.as_slice() {
        [c] => *c,
        _ => base,
    }
}

type Stripped = Vec<(char, Option<char>)>;

fn strip(word: &[char]) -> Stripped {
    word.iter().map(|&c| split_tone(c)).collect()
}

fn bases(st: &Stripped) -> Vec<char> {
    st.iter().map(|&(b, _)| b).collect()
}

fn rebuild(st: &Stripped) -> Vec<char> {
    st.iter().map(|&(b, t)| with_tone(b, t)).collect()
}

fn put_tone(st: &Stripped, tone: char, at: usize) -> Vec<char> {
    st.iter()
        .enumerate()
        .map(|(i, &(b, _))| if i == at { with_tone(b, Some(tone)) } else { b })
        .collect()
}

// Arguments below are toneless; callers lowercase first where case matters.
fn is_vowel(c: char) -> bool {
    "aăâeêioôơuưy".contains(lower(c))
}

fn is_modified_vowel(c: char) -> bool {
    "ăâêôơư".contains(lower(c))
}

fn is_vn_specific(c: char) -> bool {
    "ăâêôơưđ".contains(lower(c))
}

/// Whether the word is plausibly meant as Vietnamese (so structural rules may judge it).
fn looks_vietnamese(st: &Stripped) -> bool {
    st.iter().any(|&(b, t)| t.is_some() || is_vn_specific(b))
        && st.iter().all(|&(b, _)| b.is_alphabetic())
}

/// Index range of the vowel nucleus; the `u` of `qu` and the `i` of `gi` + vowel belong to the
/// onset.
fn nucleus(base: &[char]) -> Option<(usize, usize)> {
    let lb: Vec<char> = base.iter().map(|&c| lower(c)).collect();
    let mut start = lb.iter().position(|&c| is_vowel(c))?;
    let next_is_vowel = lb.get(start + 1).is_some_and(|&c| is_vowel(c));
    if start > 0
        && next_is_vowel
        && ((lb[start] == 'u' && lb[start - 1] == 'q')
            || (lb[start] == 'i' && lb[start - 1] == 'g'))
    {
        start += 1;
    }
    let mut end = start;
    while end < lb.len() && is_vowel(lb[end]) {
        end += 1;
    }
    Some((start, end))
}

/// Index of the char that should carry the tone.
fn tone_index(base: &[char], new_style: bool) -> Option<usize> {
    let (s, e) = nucleus(base)?;
    let lb: Vec<char> = base.iter().map(|&c| lower(c)).collect();
    if let Some(i) = (s..e).rev().find(|&i| is_modified_vowel(lb[i])) {
        return Some(i);
    }
    match e - s {
        1 => Some(s),
        2 => {
            let has_coda = e < lb.len();
            if has_coda {
                Some(s + 1)
            } else if matches!((lb[s], lb[s + 1]), ('o', 'a') | ('o', 'e') | ('u', 'y')) {
                Some(if new_style { s + 1 } else { s })
            } else {
                Some(s)
            }
        }
        _ => Some(s + 1),
    }
}

// ---------------------------------------------------------------------------------------------
// Syllable validity (used only as an oracle for suggestions, so gaps cause misses, not false
// alarms)
// ---------------------------------------------------------------------------------------------

const ONSETS: &[&str] = &[
    "", "ngh", "ng", "nh", "kh", "ph", "th", "tr", "gh", "gi", "ch", "qu", "b", "c", "d", "đ", "g",
    "h", "k", "l", "m", "n", "r", "s", "t", "v", "x",
];

// Nucleus -> allowed codas ("" is an open syllable).
const RIMES: &[(&str, &[&str])] = &[
    (
        "a",
        &[
            "", "c", "ch", "i", "m", "n", "ng", "nh", "o", "p", "t", "u", "y",
        ],
    ),
    ("ă", &["c", "m", "n", "ng", "p", "t"]),
    ("â", &["c", "m", "n", "ng", "p", "t", "u", "y"]),
    ("e", &["", "c", "m", "n", "ng", "o", "p", "t"]),
    ("ê", &["", "ch", "m", "n", "nh", "p", "t", "u"]),
    ("i", &["", "ch", "m", "n", "nh", "p", "t", "u"]),
    ("o", &["", "c", "i", "m", "n", "ng", "p", "t"]),
    ("ô", &["", "c", "i", "m", "n", "ng", "p", "t"]),
    ("ơ", &["", "i", "m", "n", "p", "t"]),
    ("u", &["", "c", "i", "m", "n", "ng", "p", "t"]),
    ("ư", &["", "c", "i", "n", "ng", "t", "u"]),
    ("y", &[""]),
    ("ia", &[""]),
    ("iê", &["c", "m", "n", "ng", "p", "t", "u"]),
    ("ya", &[""]),
    ("yê", &["m", "n", "ng", "t", "u"]),
    ("ua", &[""]),
    ("uâ", &["n", "ng", "t", "y"]),
    ("uô", &["c", "i", "m", "n", "ng", "t"]),
    ("uê", &["", "ch", "n", "nh"]),
    ("uy", &["", "ch", "nh", "t", "u"]),
    ("uyê", &["n", "t"]),
    ("ưa", &[""]),
    ("ươ", &["c", "i", "m", "n", "ng", "p", "t", "u"]),
    (
        "oa",
        &["", "c", "ch", "i", "m", "n", "ng", "nh", "p", "t", "y"],
    ),
    ("oă", &["c", "m", "n", "ng", "t"]),
    ("oe", &["", "n", "o", "t"]),
    ("oo", &["c", "ng"]),
    ("uơ", &[""]),
];

fn front_vowel(c: char) -> bool {
    matches!(c, 'e' | 'ê' | 'i' | 'y')
}

fn onset_agrees(onset: &str, first: char) -> bool {
    match onset {
        "c" => !front_vowel(first),
        "k" => front_vowel(first),
        "g" => !matches!(first, 'e' | 'ê'),
        "gh" | "ngh" => matches!(first, 'e' | 'ê' | 'i'),
        "ng" => !matches!(first, 'e' | 'ê' | 'i'),
        _ => true,
    }
}

fn rime_ok(onset: &str, rime: &str) -> Option<&'static str> {
    // After `qu`, the `y` nucleus takes the codas it takes nowhere else (quỳnh, quýt).
    if onset == "qu" && rime.starts_with('y') {
        let coda = &rime['y'.len_utf8()..];
        let allowed: [&'static str; 7] = ["", "nh", "t", "u", "n", "ch", "p"];
        if let Some(c) = allowed.iter().copied().find(|&c| c == coda) {
            return Some(c);
        }
    }
    for (nucleus, codas) in RIMES {
        if let Some(coda) = rime.strip_prefix(nucleus)
            && let Some(c) = codas.iter().copied().find(|&c| c == coda)
        {
            return Some(c);
        }
    }
    None
}

fn is_valid_syllable(chars: &[char]) -> bool {
    let st = strip(chars);
    let tones: Vec<char> = st.iter().filter_map(|&(_, t)| t).collect();
    if tones.len() > 1 {
        return false;
    }
    let tone = tones.first().copied();
    let base: String = st.iter().map(|&(b, _)| lower(b)).collect();
    ONSETS.iter().any(|onset| {
        let Some(rime) = base.strip_prefix(onset) else {
            return false;
        };
        let Some(first) = rime.chars().next() else {
            return false;
        };
        if !onset_agrees(onset, first) {
            return false;
        }
        let Some(coda) = rime_ok(onset, rime) else {
            return false;
        };
        !(matches!(coda, "c" | "ch" | "p" | "t") && !matches!(tone, Some(ACUTE | DOT_BELOW)))
    })
}

// ---------------------------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------------------------

fn rule_nfc(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for t in toks.iter().filter(|t| t.kind == Kind::Word) {
        let s: String = src[t.start..t.end].iter().collect();
        if !is_nfc(&s) {
            let fixed: Vec<char> = s.nfc().collect();
            out.push(lint(
                Span::new(t.start, t.end),
                LintKind::Formatting,
                "Dấu tiếng Việt đang ở dạng tổ hợp (NFD). Nên chuẩn hóa sang Unicode NFC.",
                vec![Suggestion::ReplaceWith(fixed)],
            ));
        }
    }
    out
}

fn rule_tone_style(src: &[char], toks: &[Tok], style: ToneStyle) -> Vec<Lint> {
    struct Hit {
        span: Span<char>,
        written_new: bool,
        as_old: Vec<char>,
        as_new: Vec<char>,
    }
    let mut hits = Vec::new();
    for (span, w) in words(src, toks) {
        let st = strip(w);
        let toned: Vec<usize> = st
            .iter()
            .enumerate()
            .filter(|(_, (_, t))| t.is_some())
            .map(|(i, _)| i)
            .collect();
        let [at] = toned.as_slice() else { continue };
        let base = bases(&st);
        let Some((s, e)) = nucleus(&base) else {
            continue;
        };
        let lb: Vec<char> = base.iter().map(|&c| lower(c)).collect();
        // The old/new distinction exists only for open syllables with a two-vowel nucleus.
        if e - s != 2 || e != lb.len() {
            continue;
        }
        if !matches!((lb[s], lb[s + 1]), ('o', 'a') | ('o', 'e') | ('u', 'y')) {
            continue;
        }
        if *at != s && *at != s + 1 {
            continue;
        }
        let tone = st[*at].1.unwrap_or(ACUTE);
        hits.push(Hit {
            span,
            written_new: *at == s + 1,
            as_old: put_tone(&st, tone, s),
            as_new: put_tone(&st, tone, s + 1),
        });
    }
    let target_new = match style {
        ToneStyle::Old => false,
        ToneStyle::New => true,
        ToneStyle::Auto => {
            let new = hits.iter().filter(|h| h.written_new).count();
            new > hits.len() - new
        }
    };
    hits.into_iter()
        .filter(|h| h.written_new != target_new)
        .map(|h| {
            let fixed = if target_new { h.as_new } else { h.as_old };
            lint(
                h.span,
                LintKind::Style,
                "Vị trí dấu thanh không thống nhất trong văn bản (hòa/hoà, thủy/thuỷ). Hãy chọn một kiểu.",
                vec![Suggestion::ReplaceWith(fixed)],
            )
        })
        .collect()
}

fn rule_tone_placement(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (span, w) in words(src, toks) {
        let st = strip(w);
        if !looks_vietnamese(&st) {
            continue;
        }
        let toned: Vec<usize> = st
            .iter()
            .enumerate()
            .filter(|(_, (_, t))| t.is_some())
            .map(|(i, _)| i)
            .collect();
        let [at] = toned.as_slice() else { continue };
        let base = bases(&st);
        let (Some(old), Some(new)) = (tone_index(&base, false), tone_index(&base, true)) else {
            continue;
        };
        if *at == old || *at == new {
            continue;
        }
        let Some(tone) = st[*at].1 else { continue };
        out.push(lint(
            span,
            LintKind::Typo,
            "Dấu thanh đặt sai nguyên âm.",
            vec![Suggestion::ReplaceWith(put_tone(&st, tone, old))],
        ));
    }
    out
}

fn rule_invalid_tone(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (span, w) in words(src, toks) {
        let st = strip(w);
        if !looks_vietnamese(&st) {
            continue;
        }
        let toned: Vec<(usize, char)> = st
            .iter()
            .enumerate()
            .filter_map(|(i, &(_, t))| t.map(|t| (i, t)))
            .collect();
        if toned.len() > 1 {
            out.push(lint(
                span,
                LintKind::Typo,
                "Âm tiết có nhiều hơn một dấu thanh.",
                vec![],
            ));
            continue;
        }
        let lb: String = st.iter().map(|&(b, _)| lower(b)).collect();
        let stop =
            lb.ends_with('c') || lb.ends_with('p') || lb.ends_with('t') || lb.ends_with("ch");
        if !stop {
            continue;
        }
        let base = bases(&st);
        let at = match toned.first() {
            Some(&(_, ACUTE | DOT_BELOW)) => continue,
            Some(&(i, _)) => i,
            None => {
                // Abbreviations such as ĐT or ĐHQG are legitimately toneless.
                if st.iter().all(|&(b, _)| !b.is_lowercase()) {
                    continue;
                }
                match tone_index(&base, false) {
                    Some(i) => i,
                    None => continue,
                }
            }
        };
        out.push(lint(
            span,
            LintKind::Spelling,
            "Âm tiết kết thúc bằng c, ch, p, t chỉ có thể mang dấu sắc hoặc dấu nặng.",
            vec![
                Suggestion::ReplaceWith(put_tone(&st, ACUTE, at)),
                Suggestion::ReplaceWith(put_tone(&st, DOT_BELOW, at)),
            ],
        ));
    }
    out
}

fn rule_spelling_agreement(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (span, w) in words(src, toks) {
        // Capitalized words are skipped: place names and ethnic names (Kon Tum, Kông Chro)
        // legitimately break these rules.
        if !w.first().is_some_and(|c| c.is_lowercase()) {
            continue;
        }
        let mut st = strip(w);
        if !looks_vietnamese(&st) {
            continue;
        }
        let lb: Vec<char> = st.iter().map(|&(b, _)| lower(b)).collect();
        let at = |i: usize| lb.get(i).copied().unwrap_or(' ');
        let back = |c: char| matches!(c, 'a' | 'ă' | 'â' | 'o' | 'ô' | 'ơ' | 'u' | 'ư');
        let msg: &str = match (at(0), at(1)) {
            ('c', x) if x != 'h' && front_vowel(x) => {
                st[0].0 = 'k';
                "Trước e, ê, i, y viết \"k\", không viết \"c\"."
            }
            ('k', x) if x != 'h' && back(x) => {
                st[0].0 = 'c';
                "Trước a, ă, â, o, ô, ơ, u, ư viết \"c\", không viết \"k\"."
            }
            ('g', 'h') if back(at(2)) => {
                st.remove(1);
                "Trước a, o, u viết \"g\", không viết \"gh\"."
            }
            ('g', 'e' | 'ê') => {
                st.insert(1, ('h', None));
                "Trước e, ê viết \"gh\", không viết \"g\"."
            }
            ('n', 'g') if at(2) == 'h' && back(at(3)) => {
                st.remove(2);
                "Trước a, o, u viết \"ng\", không viết \"ngh\"."
            }
            ('n', 'g') if matches!(at(2), 'e' | 'ê' | 'i') => {
                st.insert(2, ('h', None));
                "Trước e, ê, i viết \"ngh\", không viết \"ng\"."
            }
            _ => continue,
        };
        out.push(lint(
            span,
            LintKind::Spelling,
            msg,
            vec![Suggestion::ReplaceWith(rebuild(&st))],
        ));
    }
    out
}

fn telex_decode(lw: &str, vn_doc: bool) -> Option<Vec<char>> {
    let tone_key = lw
        .chars()
        .last()
        .filter(|k| "sfrxj".contains(*k) && lw.len() >= 3);
    let core = if tone_key.is_some() {
        &lw[..lw.len() - 1]
    } else {
        lw
    };
    let mut s = core.to_string();
    let mut mods = 0;
    let mut has_dd = false;
    for (from, to) in [
        ("dd", "đ"),
        ("uow", "ươ"),
        ("aa", "â"),
        ("ee", "ê"),
        ("oo", "ô"),
        ("aw", "ă"),
        ("ow", "ơ"),
        ("uw", "ư"),
    ] {
        let n = s.matches(from).count();
        if n > 0 {
            mods += n;
            has_dd |= from == "dd";
            s = s.replace(from, to);
        }
    }
    // Short English words ("see", "own", "bees") also decode to valid syllables, so require
    // either a typed `dd`, or a tone key inside a document that is otherwise Vietnamese.
    if mods == 0 || !(has_dd || (tone_key.is_some() && vn_doc)) {
        return None;
    }
    let mut chars: Vec<char> = s.chars().collect();
    if let Some(k) = tone_key {
        let tone = match k {
            's' => ACUTE,
            'f' => GRAVE,
            'r' => HOOK,
            'x' => TILDE,
            _ => DOT_BELOW,
        };
        let st = strip(&chars);
        let at = tone_index(&bases(&st), false)?;
        chars = put_tone(&st, tone, at);
    }
    is_valid_syllable(&chars).then_some(chars)
}

fn restore_case(original: &[char], mut decoded: Vec<char>) -> Vec<char> {
    let upper = |c: &char| c.is_uppercase();
    if original.len() > 1 && original.iter().all(upper) {
        return decoded.iter().flat_map(|c| c.to_uppercase()).collect();
    }
    if original.first().is_some_and(upper)
        && let Some(first) = decoded.first().copied()
    {
        let up: Vec<char> = first.to_uppercase().collect();
        decoded.splice(0..1, up);
    }
    decoded
}

fn rule_telex_residue(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let vn_doc = words(src, toks).any(|(_, w)| looks_vietnamese(&strip(w)));
    let mut out = Vec::new();
    for (span, w) in words(src, toks) {
        if w.len() < 2 || !w.iter().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        let lw: String = w.iter().map(|c| c.to_ascii_lowercase()).collect();
        if let Some(decoded) = telex_decode(&lw, vn_doc) {
            out.push(lint(
                span,
                LintKind::Typo,
                "Có vẻ là phím Telex chưa được chuyển đổi.",
                vec![Suggestion::ReplaceWith(restore_case(w, decoded))],
            ));
        }
    }
    out
}

fn url_like_run(src: &[char], at: usize) -> bool {
    let mut s = at;
    while s > 0 && !src[s - 1].is_whitespace() {
        s -= 1;
    }
    let mut e = at;
    while e < src.len() && !src[e].is_whitespace() {
        e += 1;
    }
    let run: String = src[s..e].iter().collect();
    run.contains("://") || run.contains('@') || run.contains('/') || run.starts_with("www.")
}

fn rule_spacing(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| toks[j]);
        let next = toks.get(i + 1).copied();
        match t.kind {
            Kind::Space => {
                if t.end - t.start >= 2
                    && prev.is_some_and(|p| p.kind != Kind::Newline)
                    && next.is_some_and(|n| n.kind != Kind::Newline)
                {
                    out.push(lint(
                        Span::new(t.start, t.end),
                        LintKind::Formatting,
                        "Có nhiều khoảng trắng liên tiếp.",
                        vec![Suggestion::ReplaceWith(vec![' '])],
                    ));
                }
                if let (Some(p), Some(n)) = (prev, next)
                    && p.kind == Kind::Word
                    && n.kind == Kind::Punct
                    && n.end - n.start == 1
                {
                    let c = src[n.start];
                    let after = src.get(n.end).copied();
                    let after_ok = after.is_none_or(|a| a.is_whitespace());
                    let time_or_ratio = c == ':' && src[p.end - 1].is_ascii_digit();
                    if matches!(c, ',' | ';' | '!' | '?' | '.' | ':') && !time_or_ratio {
                        if after_ok {
                            out.push(lint(
                                Span::new(t.start, t.end),
                                LintKind::Punctuation,
                                "Không có khoảng trắng trước dấu câu.",
                                vec![Suggestion::Remove],
                            ));
                        } else if (matches!(c, ',' | ';' | '!' | '?')
                            && after.is_some_and(|a| a.is_alphabetic())
                            || c == '.' && after.is_some_and(|a| a.is_uppercase()))
                            && !url_like_run(src, n.start)
                        {
                            // " ,b": the space is on the wrong side of the mark.
                            out.push(lint(
                                Span::new(t.start, n.end),
                                LintKind::Punctuation,
                                "Khoảng trắng đặt sai chỗ quanh dấu câu.",
                                vec![Suggestion::ReplaceWith(vec![c, ' '])],
                            ));
                        }
                    }
                }
            }
            Kind::Punct if t.end - t.start == 1 => {
                let (Some(p), Some(n)) = (prev, next) else {
                    continue;
                };
                if p.kind != Kind::Word || n.kind != Kind::Word {
                    continue;
                }
                let c = src[t.start];
                let before = src[p.end - 1];
                let after = src[n.start];
                let missing = match c {
                    ',' | ';' | '!' | '?' => before.is_alphabetic() && after.is_alphabetic(),
                    '.' => before.is_lowercase() && after.is_uppercase(),
                    _ => false,
                };
                if missing && !url_like_run(src, t.start) {
                    out.push(lint(
                        Span::new(t.start, t.end),
                        LintKind::Punctuation,
                        "Thiếu khoảng trắng sau dấu câu.",
                        vec![Suggestion::InsertAfter(vec![' '])],
                    ));
                }
            }
            _ => {}
        }
    }
    out
}

const FUNCTION_WORDS: &[&str] = &[
    "và", "của", "các", "những", "để", "với", "trong", "nếu", "rằng", "nhưng",
];

fn nfc_lower(w: &[char]) -> String {
    w.iter()
        .collect::<String>()
        .nfc()
        .collect::<String>()
        .to_lowercase()
}

fn rule_repeated_punct(src: &[char]) -> Vec<Lint> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < src.len() {
        let c = src[i];
        let mut j = i + 1;
        while j < src.len() && src[j] == c {
            j += 1;
        }
        // "..." is an ellipsis; "!!" / "??" are emphasis but still non-standard in prose.
        if j - i >= 2 && matches!(c, ',' | ';' | ':' | '!' | '?') || c == '.' && j - i == 2 {
            out.push(lint(
                Span::new(i, j),
                LintKind::Punctuation,
                format!("Dấu \"{c}\" bị lặp."),
                vec![Suggestion::ReplaceWith(vec![c])],
            ));
        }
        i = j;
    }
    out
}

fn rule_repeated_word(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for win in toks.windows(3) {
        let [a, sp, b] = win else { continue };
        if a.kind != Kind::Word || sp.kind != Kind::Space || b.kind != Kind::Word {
            continue;
        }
        let wa = nfc_lower(&src[a.start..a.end]);
        if FUNCTION_WORDS.contains(&wa.as_str()) && wa == nfc_lower(&src[b.start..b.end]) {
            out.push(lint(
                Span::new(a.end, b.end),
                LintKind::Repetition,
                format!("Từ \"{wa}\" bị lặp."),
                vec![Suggestion::Remove],
            ));
        }
    }
    out
}

fn rule_sentence_capitalization(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for win in toks.windows(4) {
        let [word, punct, sp, next] = win else {
            continue;
        };
        if word.kind != Kind::Word
            || punct.kind != Kind::Punct
            || punct.end - punct.start != 1
            || sp.kind != Kind::Space
            || next.kind != Kind::Word
        {
            continue;
        }
        if !matches!(src[punct.start], '.' | '!' | '?') {
            continue;
        }
        // Skip ellipses ("...") and abbreviations: only a lowercase word of 3+ letters before
        // the mark counts as a sentence end.
        if punct.start > 0 && src[punct.start - 1] == src[punct.start] {
            continue;
        }
        let w = &src[word.start..word.end];
        let wl = nfc_lower(w);
        if w.len() < 3
            || !w.iter().all(|c| c.is_lowercase())
            || matches!(wl.as_str(), "etc" | "nxb" | "www")
        {
            continue;
        }
        let first = src[next.start];
        if first.is_lowercase() {
            let up: Vec<char> = first.to_uppercase().collect();
            out.push(lint(
                Span::new(next.start, next.start + 1),
                LintKind::Capitalization,
                "Chữ cái đầu câu cần viết hoa.",
                vec![Suggestion::ReplaceWith(up)],
            ));
        }
    }
    out
}

// Hand-curated; every entry is a widely documented misspelling, not a stylistic preference.
const MISSPELLINGS: &[(&str, &str)] = &[
    ("xử dụng", "sử dụng"),
    ("sắp sếp", "sắp xếp"),
    ("xuất xắc", "xuất sắc"),
    ("xác xuất", "xác suất"),
    ("tập chung", "tập trung"),
    ("chỉnh chu", "chỉn chu"),
    ("thăm quan", "tham quan"),
    ("trân thành", "chân thành"),
    ("dành giật", "giành giật"),
    ("sáng xuốt", "sáng suốt"),
    ("xin lổi", "xin lỗi"),
    ("giúp đở", "giúp đỡ"),
    ("bổ xung", "bổ sung"),
    ("sát nhập", "sáp nhập"),
    ("xát nhập", "sáp nhập"),
    ("trao dồi", "trau dồi"),
    ("nghành", "ngành"),
];

fn rule_common_misspellings(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    let word_toks: Vec<(usize, &Tok)> = toks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind == Kind::Word)
        .collect();
    for (k, &(i, first)) in word_toks.iter().enumerate() {
        for (wrong, right) in MISSPELLINGS {
            let parts: Vec<&str> = wrong.split(' ').collect();
            if nfc_lower(&src[first.start..first.end]) != parts[0] {
                continue;
            }
            let mut last = first;
            let mut ok = true;
            for (n, part) in parts.iter().enumerate().skip(1) {
                let Some(&(j, w)) = word_toks.get(k + n) else {
                    ok = false;
                    break;
                };
                // Words must be separated by exactly one space token of length 1.
                let sep = toks[j - 1];
                if j != i + 2 * n
                    || sep.kind != Kind::Space
                    || sep.end - sep.start != 1
                    || nfc_lower(&src[w.start..w.end]) != *part
                {
                    ok = false;
                    break;
                }
                last = w;
            }
            if !ok {
                continue;
            }
            let span = Span::new(first.start, last.end);
            let original = &src[span.start..span.end];
            out.push(lint(
                span,
                LintKind::Nonstandard,
                format!("Sai chính tả: \"{wrong}\" nên viết là \"{right}\"."),
                vec![Suggestion::replace_with_match_case(
                    right.chars().collect(),
                    original,
                )],
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Linter
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Linter {
    pub tone_style: ToneStyle,
    disabled: HashSet<&'static str>,
}

impl Linter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_tone_style(mut self, style: ToneStyle) -> Self {
        self.tone_style = style;
        self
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

    pub fn lint(&self, text: &str) -> Vec<Lint> {
        let src: Vec<char> = text.chars().collect();
        self.lint_chars(&src)
    }

    pub fn lint_chars(&self, src: &[char]) -> Vec<Lint> {
        self.lint_tagged(src).into_iter().map(|(_, l)| l).collect()
    }

    /// Lints paired with the name of the rule that produced them.
    pub fn lint_tagged(&self, src: &[char]) -> Vec<(&'static str, Lint)> {
        let tag = crate::tag;
        let toks = tokenize(src);
        let on = |n: &str| !self.disabled.contains(n);
        let mut out = Vec::new();
        if on("nfc") {
            out.extend(tag("nfc", rule_nfc(src, &toks)));
        }
        if on("tone_style") {
            out.extend(tag(
                "tone_style",
                rule_tone_style(src, &toks, self.tone_style),
            ));
        }
        if on("tone_placement") {
            out.extend(tag("tone_placement", rule_tone_placement(src, &toks)));
        }
        if on("invalid_tone") {
            out.extend(tag("invalid_tone", rule_invalid_tone(src, &toks)));
        }
        if on("spelling_agreement") {
            out.extend(tag(
                "spelling_agreement",
                rule_spelling_agreement(src, &toks),
            ));
        }
        if on("telex_residue") {
            out.extend(tag("telex_residue", rule_telex_residue(src, &toks)));
        }
        if on("spacing") {
            out.extend(tag("spacing", rule_spacing(src, &toks)));
        }
        if on("repeated_punct") {
            out.extend(tag("repeated_punct", rule_repeated_punct(src)));
        }
        if on("repeated_word") {
            out.extend(tag("repeated_word", rule_repeated_word(src, &toks)));
        }
        if on("sentence_capitalization") {
            out.extend(tag(
                "sentence_capitalization",
                rule_sentence_capitalization(src, &toks),
            ));
        }
        if on("common_misspellings") {
            out.extend(tag(
                "common_misspellings",
                rule_common_misspellings(src, &toks),
            ));
        }
        out.sort_by_key(|(_, l)| (l.span.start, l.span.end));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apply_first_suggestions;

    fn fixed(text: &str) -> String {
        apply_first_suggestions(text, &Linter::new().lint(text))
    }

    fn count(text: &str) -> usize {
        Linter::new().lint(text).len()
    }

    #[test]
    fn punctuation_spacing_and_repeats() {
        assert_eq!(fixed("Trái cây .Trái xoài"), "Trái cây. Trái xoài");
        assert_eq!(fixed("Đẹp quá!! Thật,, vậy"), "Đẹp quá! Thật, vậy");
        assert_eq!(fixed("Ừ.. thôi"), "Ừ. thôi");
        // Ellipsis, version numbers and lowercase after " ." are left alone.
        assert_eq!(count("Ừ... thôi, bản 1.2 nhé"), 0);
    }

    #[test]
    fn misplaced_tone_is_fixed() {
        assert_eq!(
            fixed("Sách cuả tôi, tuôỉ trẻ, ngươì ta"),
            "Sách của tôi, tuổi trẻ, người ta"
        );
    }

    #[test]
    fn clean_vietnamese_has_no_lints() {
        for t in [
            "Tôi đang học tiếng Việt. Hôm nay trời đẹp, chúng ta đi chơi nhé!",
            "Thủ đô của Việt Nam là Hà Nội, một thành phố rất đẹp.",
            "Giá 3,5 triệu đồng lúc 10:30 ngày 1.000 người đến.",
            "Anh ấy nói: \"Quốc gia này có nhiều quyền lợi.\" Hoàn toàn đúng.",
            "Trường học này nằm gần quảng trường, khuyên bạn đi sớm.",
        ] {
            assert_eq!(Linter::new().lint(t), vec![], "unexpected lints in: {t}");
        }
    }

    #[test]
    fn english_text_is_left_alone() {
        assert_eq!(
            count("See the bees too. The good moon room, own it. Add buddy.id e-mail a@b.com"),
            0
        );
    }

    #[test]
    fn nfc_is_fixed() {
        let nfd: String = "Việt Nam".nfd().collect();
        assert_ne!(nfd, "Việt Nam");
        assert_eq!(fixed(&nfd), "Việt Nam");
    }

    #[test]
    fn tone_style_follows_majority_and_can_be_forced() {
        // Two old-style, one new-style: the new-style word is the minority.
        assert_eq!(
            fixed("hòa bình, thủy điện, hoà nhập"),
            "hòa bình, thủy điện, hòa nhập"
        );
        let l = Linter::new().with_tone_style(ToneStyle::New);
        let t = "hòa bình";
        assert_eq!(apply_first_suggestions(t, &l.lint(t)), "hoà bình");
        // Closed syllables are not ambiguous.
        assert_eq!(count("hoàn toàn, toán học, thuyền"), 0);
        // qu- keeps the tone on the vowel after u.
        assert_eq!(count("quý, quỳnh"), 0);
    }

    #[test]
    fn tone_style_keeps_case_and_tone() {
        let l = Linter::new().with_tone_style(ToneStyle::New);
        let t = "Hỏa, Tòa";
        assert_eq!(apply_first_suggestions(t, &l.lint(t)), "Hoả, Toà");
    }

    #[test]
    fn invalid_tone_flags_stop_codas() {
        let lints = Linter::new().lint("đàt");
        assert_eq!(lints.len(), 1);
        let got: Vec<String> = lints[0]
            .suggestions
            .iter()
            .map(|s| match s {
                Suggestion::ReplaceWith(c) => c.iter().collect(),
                _ => String::new(),
            })
            .collect();
        assert_eq!(got, vec!["đát", "đạt"]);
        // Toneless stop coda with a Vietnamese letter.
        assert_eq!(Linter::new().lint("đat").len(), 1);
        // Abbreviations are fine, as are valid words.
        assert_eq!(count("ĐT ĐHQG đạt việc đặc biệt học sách"), 0);
        // Two tone marks in one syllable.
        assert_eq!(Linter::new().lint("hóà").len(), 1);
    }

    #[test]
    fn spelling_agreement() {
        assert_eq!(fixed("cỉ"), "kỉ");
        assert_eq!(fixed("kơ"), "cơ");
        assert_eq!(fixed("ngĩ"), "nghĩ");
        assert_eq!(fixed("nghỏ"), "ngỏ");
        assert_eq!(fixed("gê"), "ghê");
        assert_eq!(fixed("ghơ"), "gơ");
        // Valid orthography and capitalized names are untouched.
        assert_eq!(count("kể cả nghe nghĩ ghi ghế gần gõ cơ kỳ"), 0);
        assert_eq!(count("Kông Chro, Kơ Tu"), 0);
    }

    #[test]
    fn telex_residue() {
        assert_eq!(fixed("Tôi đi ddi"), "Tôi đi đi");
        assert_eq!(fixed("Tôi yêu Vieetj Nam"), "Tôi yêu Việt Nam");
        assert_eq!(fixed("Ddaay là nhà"), "Đây là nhà");
        // Plain English words are not Telex.
        assert_eq!(count("good book add odd see"), 0);
        // A tone key alone is not evidence without a document in Vietnamese.
        assert_eq!(count("bees sees"), 0);
    }

    #[test]
    fn spacing() {
        assert_eq!(fixed("Xin chào ,bạn nhé !"), "Xin chào, bạn nhé!");
        assert_eq!(fixed("Một  hai"), "Một hai");
        assert_eq!(fixed("hết rồi.Tiếp theo"), "hết rồi. Tiếp theo");
        assert_eq!(fixed("a,b rồi"), "a, b rồi");
        // Indentation, numbers, times, URLs and TP. abbreviations are fine.
        assert_eq!(count("  thụt lề\n    cũng được"), 0);
        assert_eq!(count("3,14 và 10 : 30 và 1.5"), 0);
        assert_eq!(count("xem https://a.vn/x?a=b,c và TP.Hồ Chí Minh"), 0);
    }

    #[test]
    fn repeated_function_words() {
        assert_eq!(fixed("Tôi và và bạn"), "Tôi và bạn");
        assert_eq!(fixed("của Của nhà"), "của nhà");
        // Reduplication is normal Vietnamese.
        assert_eq!(count("nhà nhà, người người, đẹp đẹp, ngày ngày"), 0);
    }

    #[test]
    fn sentence_capitalization() {
        assert_eq!(
            fixed("Hôm nay trời đẹp. chúng ta đi"),
            "Hôm nay trời đẹp. Chúng ta đi"
        );
        assert_eq!(fixed("Thật sao? đúng vậy"), "Thật sao? Đúng vậy");
        assert_eq!(fixed("Đi. đã"), "Đi. đã");
        // Ellipsis, list numbers and etc. do not end a sentence.
        assert_eq!(
            count("Nhưng... không sao. 1. mục một, v.v. rồi etc. sau"),
            0
        );
    }

    #[test]
    fn common_misspellings_keep_case() {
        assert_eq!(fixed("Xử dụng phần mềm"), "Sử dụng phần mềm");
        assert_eq!(fixed("sắp sếp lại và sát nhập"), "sắp xếp lại và sáp nhập");
        // Two words separated by punctuation are not a match.
        assert_eq!(count("sắp, sếp"), 0);
    }

    #[test]
    fn rules_can_be_disabled() {
        let l = Linter::new().disable("spacing").disable("no_such_rule");
        assert_eq!(l.lint("a ,b").len(), 0);
        assert_eq!(Linter::rules().len(), 11);
    }

    #[test]
    fn valid_syllable_oracle() {
        for ok in [
            "việt",
            "đi",
            "tiếng",
            "trường",
            "giết",
            "quỳnh",
            "nghiêng",
            "hoàn",
            "khuỷu",
            "nga",
            "tiêng",
        ] {
            let c: Vec<char> = ok.chars().collect();
            assert!(is_valid_syllable(&c), "{ok} should be valid");
        }
        for bad in ["viêt", "đit", "cê", "kan", "tieng", "ngi"] {
            let c: Vec<char> = bad.chars().collect();
            assert!(!is_valid_syllable(&c), "{bad} should be invalid");
        }
    }
}
