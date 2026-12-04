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
        name: "proper_noun",
        description: "Flags place and nationality names written without capitals ('việt nam', 'tiếng nhật').",
    },
    RuleInfo {
        name: "teencode",
        description: "Flags chat abbreviations such as 'ko', 'dc', 'nhìu'.",
    },
    RuleInfo {
        name: "iy_consistency",
        description: "Flags mixed i/y spellings of one syllable in a document ('kĩ' and 'kỹ').",
    },
    RuleInfo {
        name: "number_format",
        description: "Flags English thousands separators (1,234,567) and a space before %.",
    },
    RuleInfo {
        name: "redundant_phrase",
        description: "Flags pleonasms such as 'tái lặp lại' and 'tối ưu nhất'.",
    },
    RuleInfo {
        name: "sentence_length",
        description: "Flags sentences longer than 70 syllables.",
    },
    RuleInfo {
        name: "unknown_syllable",
        description: "Flags syllables that are in no dictionary entry ('triễn'). Needs a word list (vi_dictionary).",
    },
    RuleInfo {
        name: "stray_syllable",
        description: "Flags syllables that only exist inside compound words, used outside them ('giãi quyết'). Needs a word list (vi_dictionary).",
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
fn words<'a>(src: &'a [char], toks: &'a [Tok]) -> impl Iterator<Item = (Span, &'a [char])> {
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
    syllable(chars, true)
}

/// Whether `chars` could be a Vietnamese syllable typed without its tone mark ("mot", "viet").
pub(crate) fn could_be_syllable(chars: &[char]) -> bool {
    syllable(chars, false)
}

fn syllable(chars: &[char], check_tone: bool) -> bool {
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
        !(check_tone
            && matches!(coda, "c" | "ch" | "p" | "t")
            && !matches!(tone, Some(ACUTE | DOT_BELOW)))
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
        span: Span,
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

/// Whether the letters form a Vietnamese syllable once the tone is set aside. Loanwords such
/// as "kilômet" or "Genève" do not, and tone rules must leave them alone.
fn plausible_syllable(st: &Stripped) -> bool {
    let base = bases(st);
    tone_index(&base, false).is_some_and(|at| is_valid_syllable(&put_tone(st, ACUTE, at)))
}

fn rule_tone_placement(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (span, w) in words(src, toks) {
        let st = strip(w);
        if !looks_vietnamese(&st) || !plausible_syllable(&st) {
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
        if !looks_vietnamese(&st) || !plausible_syllable(&st) {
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
    let all: Vec<(Span, &[char])> = words(src, toks).collect();
    let vietnamese: Vec<bool> = all
        .iter()
        .map(|(_, w)| looks_vietnamese(&strip(w)))
        .collect();
    let mut out = Vec::new();
    for (k, &(span, w)) in all.iter().enumerate() {
        if w.len() < 2 || !w.iter().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        // English words such as "keeps" also decode ("kếp"). Only a word sitting among
        // Vietnamese words gets the lenient reading; an English sentence in a Vietnamese
        // document does not.
        let same_line = |j: usize| {
            let (a, b) = (all[j.min(k)].0.end, all[j.max(k)].0.start);
            a > b || !src[a..b].contains(&'\n')
        };
        let near =
            (k.saturating_sub(3)..(k + 4).min(all.len())).any(|j| vietnamese[j] && same_line(j));
        let lw: String = w.iter().map(|c| c.to_ascii_lowercase()).collect();
        if let Some(decoded) = telex_decode(&lw, near) {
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
/// Second syllables that make "… xuất" a different, correct word ("thành công xuất sắc").
const XUAT_COMPOUNDS: &[&str] = &[
    "khẩu", "hiện", "sắc", "bản", "phát", "xứ", "trình", "thân", "viện", "ngũ", "chúng", "kho",
    "hàng", "quân", "cảnh", "huyết", "thần",
];

/// A phrase table entry: `(phrase, replacement, next words that make the phrase legitimate)`.
type Phrase = (&'static str, &'static str, &'static [&'static str]);

/// Common misspellings. Every entry is a sequence that is never correct Vietnamese on its own;
/// sequences that are only sometimes wrong ("cũng cố gắng", "để giành chiến thắng") are left out.
const MISSPELLINGS: &[Phrase] = &[
    ("xử dụng", "sử dụng", &[]),
    ("sữ dụng", "sử dụng", &[]),
    ("sử lý", "xử lý", &[]),
    ("sử lí", "xử lí", &[]),
    ("sắp sếp", "sắp xếp", &[]),
    ("xắp xếp", "sắp xếp", &[]),
    ("xuất xắc", "xuất sắc", &[]),
    ("xác xuất", "xác suất", &[]),
    ("tập chung", "tập trung", &[]),
    ("chỉnh chu", "chỉn chu", &[]),
    ("thăm quan", "tham quan", &[]),
    ("tham quang", "tham quan", &[]),
    ("trân thành", "chân thành", &[]),
    ("chân trọng", "trân trọng", &[]),
    ("dành giật", "giành giật", &[]),
    ("tranh dành", "tranh giành", &[]),
    ("dành lấy", "giành lấy", &[]),
    ("dành chiến thắng", "giành chiến thắng", &[]),
    ("giành dụm", "dành dụm", &[]),
    ("dấu diếm", "giấu giếm", &[]),
    ("che dấu", "che giấu", &[]),
    ("giấu hiệu", "dấu hiệu", &[]),
    ("sáng xuốt", "sáng suốt", &[]),
    ("xin lổi", "xin lỗi", &[]),
    ("giúp đở", "giúp đỡ", &[]),
    ("bổ xung", "bổ sung", &[]),
    ("sát nhập", "sáp nhập", &[]),
    ("xát nhập", "sáp nhập", &[]),
    ("trao dồi", "trau dồi", &[]),
    ("trao chuốt", "trau chuốt", &[]),
    ("trau đổi", "trao đổi", &[]),
    ("chao đổi", "trao đổi", &[]),
    ("nghành", "ngành", &[]),
    ("chia sẽ", "chia sẻ", &[]),
    ("suông sẻ", "suôn sẻ", &[]),
    ("suông sẽ", "suôn sẻ", &[]),
    ("suôn sẽ", "suôn sẻ", &[]),
    ("sơ xuất", "sơ suất", &[]),
    ("xúc tích", "súc tích", &[]),
    ("cọ sát", "cọ xát", &[]),
    ("sáng lạng", "xán lạn", &[]),
    ("sáng lạn", "xán lạn", &[]),
    ("chuẩn đoán", "chẩn đoán", &[]),
    ("vô hình chung", "vô hình trung", &[]),
    ("tựu chung", "tựu trung", &[]),
    ("dư giả", "dư dả", &[]),
    ("mạnh dạng", "mạnh dạn", &[]),
    ("lãng mạng", "lãng mạn", &[]),
    ("sửa chửa", "sửa chữa", &[]),
    ("sữa chữa", "sửa chữa", &[]),
    ("sữa chửa", "sửa chữa", &[]),
    ("chỉnh sữa", "chỉnh sửa", &[]),
    ("sữa đổi", "sửa đổi", &[]),
    ("sữa lỗi", "sửa lỗi", &[]),
    ("sửa tươi", "sữa tươi", &[]),
    ("uống sửa", "uống sữa", &[]),
    ("sửa chua", "sữa chua", &[]),
    ("sửa mẹ", "sữa mẹ", &[]),
    ("nổ lực", "nỗ lực", &[]),
    ("mâu thuẩn", "mâu thuẫn", &[]),
    ("nghĩ ngơi", "nghỉ ngơi", &[]),
    ("suy nghỉ", "suy nghĩ", &[]),
    ("nghĩ phép", "nghỉ phép", &[]),
    ("nghĩ hưu", "nghỉ hưu", &[]),
    ("vẩn còn", "vẫn còn", &[]),
    ("dể dàng", "dễ dàng", &[]),
    ("dễ dải", "dễ dãi", &[]),
    ("rỏ ràng", "rõ ràng", &[]),
    ("sẳn sàng", "sẵn sàng", &[]),
    ("có sẳn", "có sẵn", &[]),
    ("giử gìn", "giữ gìn", &[]),
    ("gìn giử", "gìn giữ", &[]),
    ("mãi mê", "mải mê", &[]),
    ("lảng phí", "lãng phí", &[]),
    ("hổ trợ", "hỗ trợ", &[]),
    ("bảo đãm", "bảo đảm", &[]),
    ("đãm bảo", "đảm bảo", &[]),
    ("kiễm tra", "kiểm tra", &[]),
    ("phát triễn", "phát triển", &[]),
    ("triễn khai", "triển khai", &[]),
    ("triễn lãm", "triển lãm", &[]),
    ("quãng cáo", "quảng cáo", &[]),
    ("giãi quyết", "giải quyết", &[]),
    ("giãi thích", "giải thích", &[]),
    ("cãi thiện", "cải thiện", &[]),
    ("cãi tiến", "cải tiến", &[]),
    ("hướng dẩn", "hướng dẫn", &[]),
    ("dẩn đến", "dẫn đến", &[]),
    ("chử ký", "chữ ký", &[]),
    ("ngôn ngử", "ngôn ngữ", &[]),
    ("nổi buồn", "nỗi buồn", &[]),
    ("nổi nhớ", "nỗi nhớ", &[]),
    ("nổi đau", "nỗi đau", &[]),
    ("nổi sợ", "nỗi sợ", &[]),
    ("nỗi tiếng", "nổi tiếng", &[]),
    ("nỗi bật", "nổi bật", &[]),
    ("nỗi lên", "nổi lên", &[]),
    ("mệt mõi", "mệt mỏi", &[]),
    ("đầy đũ", "đầy đủ", &[]),
    ("bửa ăn", "bữa ăn", &[]),
    ("bửa cơm", "bữa cơm", &[]),
    ("trãi qua", "trải qua", &[]),
    ("chải qua", "trải qua", &[]),
    ("trãi nghiệm", "trải nghiệm", &[]),
    ("trã lời", "trả lời", &[]),
    ("thõa mãn", "thỏa mãn", &[]),
    ("thỏa mản", "thỏa mãn", &[]),
    ("mẩu mã", "mẫu mã", &[]),
    ("mẩu giáo", "mẫu giáo", &[]),
    ("xả hội", "xã hội", &[]),
    ("lịch sữ", "lịch sử", &[]),
    ("tỉ mĩ", "tỉ mỉ", &[]),
    ("xem sét", "xem xét", &[]),
    ("sản suất", "sản xuất", &[]),
    ("xản xuất", "sản xuất", &[]),
    ("suất khẩu", "xuất khẩu", &[]),
    ("suất hiện", "xuất hiện", &[]),
    ("suất bản", "xuất bản", &[]),
    ("xuất ăn", "suất ăn", &[]),
    ("xâu sắc", "sâu sắc", &[]),
    ("sâu xắc", "sâu sắc", &[]),
    ("xôi nổi", "sôi nổi", &[]),
    ("xinh sắn", "xinh xắn", &[]),
    ("xinh động", "sinh động", &[]),
    ("chua sót", "chua xót", &[]),
    ("sót xa", "xót xa", &[]),
    ("thiếu xót", "thiếu sót", &[]),
    ("sai xót", "sai sót", &[]),
    ("sa sỉ", "xa xỉ", &[]),
    ("sứ sở", "xứ sở", &[]),
    ("sổ số", "xổ số", &[]),
    ("sơ xài", "sơ sài", &[]),
    ("xum họp", "sum họp", &[]),
    ("xúi dục", "xúi giục", &[]),
    ("trung cư", "chung cư", &[]),
    ("chung bình", "trung bình", &[]),
    ("trung quy", "chung quy", &[]),
    ("chuyền thống", "truyền thống", &[]),
    ("chuyện tranh", "truyện tranh", &[]),
    ("câu truyện", "câu chuyện", &[]),
    ("trò truyện", "trò chuyện", &[]),
    ("nói truyện", "nói chuyện", &[]),
    ("chở thành", "trở thành", &[]),
    ("trở hàng", "chở hàng", &[]),
    ("triều chuộng", "chiều chuộng", &[]),
    ("trêu trọc", "trêu chọc", &[]),
    ("chê chách", "chê trách", &[]),
    ("chách nhiệm", "trách nhiệm", &[]),
    ("chật tự", "trật tự", &[]),
    ("trật chội", "chật chội", &[]),
    ("chôi chảy", "trôi chảy", &[]),
    ("trôi trảy", "trôi chảy", &[]),
    ("chống trọi", "chống chọi", &[]),
    ("che trở", "che chở", &[]),
    ("chăn chở", "trăn trở", &[]),
    ("mặt dù", "mặc dù", &[]),
    ("bắc buộc", "bắt buộc", &[]),
    ("bắc đầu", "bắt đầu", &[]),
    ("mục đít", "mục đích", &[]),
    ("khúc mắt", "khúc mắc", &[]),
    ("thắc mắt", "thắc mắc", &[]),
    ("quang trọng", "quan trọng", &[]),
    ("hoang nghênh", "hoan nghênh", &[]),
    ("bàn hoàn", "bàng hoàng", &[]),
    ("vô vàng", "vô vàn", &[]),
    ("khẳn định", "khẳng định", &[]),
    ("nhất chí", "nhất trí", &[]),
    ("đọc giả", "độc giả", &[]),
    ("khán giã", "khán giả", &[]),
    ("chín mùi", "chín muồi", &[]),
    ("sang sẻ", "san sẻ", &[]),
    ("đơn giãn", "đơn giản", &[]),
    ("gian giối", "gian dối", &[]),
    ("giối trá", "dối trá", &[]),
    ("cổ máy", "cỗ máy", &[]),
    ("kiên nhẩn", "kiên nhẫn", &[]),
    ("nhẩn nại", "nhẫn nại", &[]),
    ("lẩn nhau", "lẫn nhau", &[]),
    ("lẫn tránh", "lẩn tránh", &[]),
    ("vui vẽ", "vui vẻ", &[]),
    ("vẽ đẹp", "vẻ đẹp", &[]),
    ("bản vẻ", "bản vẽ", &[]),
    ("vẻ tranh", "vẽ tranh", &[]),
    ("mạnh mẻ", "mạnh mẽ", &[]),
    ("mới mẽ", "mới mẻ", &[]),
    ("mát mẽ", "mát mẻ", &[]),
    ("sạch sẻ", "sạch sẽ", &[]),
    ("lặng lẻ", "lặng lẽ", &[]),
    ("lẽ loi", "lẻ loi", &[]),
    ("lẻ phải", "lẽ phải", &[]),
    ("có lẻ", "có lẽ", &[]),
    ("lẽ tẻ", "lẻ tẻ", &[]),
    ("vội vả", "vội vã", &[]),
    ("vất vã", "vất vả", &[]),
    ("buồn bả", "buồn bã", &[]),
    ("êm ã", "êm ả", &[]),
    ("ồn ả", "ồn ã", &[]),
    ("hối hã", "hối hả", &[]),
    ("rãnh rỗi", "rảnh rỗi", &[]),
    ("nhắc nhỡ", "nhắc nhở", &[]),
    ("bở ngở", "bỡ ngỡ", &[]),
    ("ngở ngàng", "ngỡ ngàng", &[]),
    ("cỡi mở", "cởi mở", &[]),
    ("sỡ hữu", "sở hữu", &[]),
    ("sỡ thích", "sở thích", &[]),
    ("cơ sỡ", "cơ sở", &[]),
    ("trụ sỡ", "trụ sở", &[]),
    ("thi đổ", "thi đỗ", &[]),
    ("kỹ niệm", "kỷ niệm", &[]),
    ("kỷ thuật", "kỹ thuật", &[]),
    ("kỹ luật", "kỷ luật", &[]),
    ("kỷ sư", "kỹ sư", &[]),
    ("kỹ lục", "kỷ lục", &[]),
    ("thế kỹ", "thế kỷ", &[]),
    ("kỹ nguyên", "kỷ nguyên", &[]),
    ("kỷ năng", "kỹ năng", &[]),
    ("kỷ lưỡng", "kỹ lưỡng", &[]),
    ("kỷ càng", "kỹ càng", &[]),
    ("ích kỹ", "ích kỷ", &[]),
    ("tự kỹ", "tự kỷ", &[]),
    ("năng xuất", "năng suất", XUAT_COMPOUNDS),
    ("công xuất", "công suất", XUAT_COMPOUNDS),
    ("hiệu xuất", "hiệu suất", XUAT_COMPOUNDS),
    ("lãi xuất", "lãi suất", XUAT_COMPOUNDS),
    ("áp xuất", "áp suất", XUAT_COMPOUNDS),
    ("tần xuất", "tần suất", XUAT_COMPOUNDS),
];

/// Pleonasms: the replacement says the same with fewer words.
const REDUNDANT: &[Phrase] = &[
    ("tái lặp lại", "lặp lại", &[]),
    ("tái khởi động lại", "khởi động lại", &[]),
    ("tái cấu trúc lại", "tái cấu trúc", &[]),
    ("tái sử dụng lại", "tái sử dụng", &[]),
    ("tái diễn lại", "tái diễn", &[]),
    ("tái phát lại", "tái phát", &[]),
    ("tái tạo lại", "tái tạo", &[]),
    ("người thính giả", "thính giả", &[]),
    ("người khán giả", "khán giả", &[]),
    ("người độc giả", "độc giả", &[]),
    ("tối ưu nhất", "tối ưu", &[]),
    ("nguyên nhân là do", "nguyên nhân là", &[]),
    ("lý do là vì", "lý do là", &[]),
    ("lí do là vì", "lí do là", &[]),
    ("nếu giả sử", "giả sử", &[]),
    ("đồng thời cùng lúc", "đồng thời", &[]),
    ("mục kích tận mắt", "mục kích", &[]),
];

/// Chat abbreviations and their standard spelling. Lowercase-only, so acronyms are untouched.
const TEENCODE: &[(&str, &str)] = &[
    ("ko", "không"),
    ("hok", "không"),
    ("dc", "được"),
    ("đc", "được"),
    ("ntn", "như thế nào"),
    ("mik", "mình"),
    ("trc", "trước"),
    ("cx", "cũng"),
    ("nhìu", "nhiều"),
    ("iu", "yêu"),
    ("thik", "thích"),
    ("bik", "biết"),
    ("bjk", "biết"),
    ("uk", "ừ"),
    ("nhg", "nhưng"),
    ("đg", "đang"),
    ("zậy", "vậy"),
    ("wá", "quá"),
];

/// Place and nationality names with their required capitalisation.
const PROPER_NOUNS: &[Phrase] = &[
    ("Việt Nam", "", &[]),
    ("Hà Nội", "", &[]),
    ("Hồ Chí Minh", "", &[]),
    ("Sài Gòn", "", &[]),
    ("Đà Nẵng", "", &[]),
    ("Hải Phòng", "", &[]),
    ("Cần Thơ", "", &[]),
    ("Đà Lạt", "", &[]),
    ("Nha Trang", "", &[]),
    ("Vũng Tàu", "", &[]),
    ("Hạ Long", "", &[]),
    ("Quảng Ninh", "", &[]),
    ("Nghệ An", "", &[]),
    ("Đồng Nai", "", &[]),
    ("Bình Dương", "", &[]),
    ("Nhật Bản", "", &[]),
    ("Trung Quốc", "", &[]),
    ("Hàn Quốc", "", &[]),
    ("Hoa Kỳ", "", &[]),
    ("tiếng Việt", "", &[]),
    ("tiếng Nhật", "", &[]),
    (
        "tiếng Anh",
        "",
        &["ấy", "ta", "trai", "em", "chị", "hai", "ba", "tư", "cả"],
    ),
    ("người Việt", "", &[]),
    ("người Nhật", "", &[]),
];

/// Key of a syllable that ignores case, normalisation form and where the tone mark sits
/// ("hòa" and "hoà" share a key): toneless letters, then the tone.
fn syllable_key(word: &[char]) -> String {
    let nfc: Vec<char> = word.iter().collect::<String>().nfc().collect();
    let st = strip(&nfc);
    let mut key: String = st.iter().map(|&(b, _)| lower(b)).collect();
    if let Some(t) = st.iter().find_map(|&(_, t)| t) {
        key.push(t);
    }
    key
}

/// A user-supplied Vietnamese word list. Fumint ships none: the freely available lists
/// (hunspell-vi, Hồ Ngọc Đức's Viet74K) are GPL and cannot be embedded in this crate.
#[derive(Debug, Default)]
pub struct Dictionary {
    /// Every syllable of every entry.
    syllables: HashSet<String>,
    /// One-syllable entries: syllables that are words on their own.
    single: HashSet<String>,
    /// Entries of two or more syllables.
    words: HashSet<String>,
}

impl Dictionary {
    /// Parse a list with one word or phrase per line. Hunspell `.dic` files work too: the
    /// leading count line and `/FLAGS` suffixes are ignored, as are `#` comments.
    pub fn parse(text: &str) -> Self {
        let mut d = Self::default();
        for line in text.lines() {
            let entry = line.split('/').next().unwrap_or("").trim();
            if entry.is_empty()
                || entry.starts_with('#')
                || entry.chars().all(|c| c.is_ascii_digit())
            {
                continue;
            }
            let keys: Vec<String> = entry
                .split(|c: char| c.is_whitespace() || c == '-')
                .filter(|p| !p.is_empty())
                .map(|p| syllable_key(&p.chars().collect::<Vec<_>>()))
                .collect();
            match keys.as_slice() {
                [one] => {
                    d.single.insert(one.clone());
                }
                _ => {
                    d.words.insert(keys.join(" "));
                }
            }
            d.syllables.extend(keys);
        }
        d
    }

    pub fn len(&self) -> usize {
        self.syllables.len() + self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Onset pairs that are pronounced alike in some dialects.
const ONSET_CONFUSIONS: &[&[&str]] = &[&["s", "x"], &["ch", "tr"], &["d", "gi", "r"], &["l", "n"]];
/// Final consonant pairs that are pronounced alike in some dialects.
const CODA_CONFUSIONS: &[(&str, &str)] = &[("ng", "n"), ("n", "ng"), ("c", "t"), ("t", "c")];

/// Spellings that sound like `word` to many speakers: hỏi/ngã swapped, a confusable onset or
/// final consonant, i/y. Returned as [`syllable_key`]s paired with the respelled syllable.
fn sound_alikes(word: &[char]) -> Vec<(String, Vec<char>)> {
    let nfc: Vec<char> = word.iter().collect::<String>().nfc().collect();
    let st = strip(&nfc);
    let base: String = st.iter().map(|&(b, _)| lower(b)).collect();
    let tone = st.iter().find_map(|&(_, t)| t);
    let Some(onset) = ONSETS
        .iter()
        .filter(|o| base.starts_with(**o) && base.len() > o.len())
        .max_by_key(|o| o.len())
    else {
        return Vec::new();
    };
    let rime = &base[onset.len()..];

    let mut forms: Vec<(String, Option<char>)> = Vec::new();
    match tone {
        Some(HOOK) => forms.push((base.clone(), Some(TILDE))),
        Some(TILDE) => forms.push((base.clone(), Some(HOOK))),
        _ => {}
    }
    for group in ONSET_CONFUSIONS {
        if group.contains(onset) {
            for other in group.iter().filter(|o| *o != onset) {
                // "gi" absorbs a following "i": gì, not giì.
                let r = if *other == "gi" && rime.starts_with('i') && rime.len() > 1 {
                    &rime[1..]
                } else {
                    rime
                };
                forms.push((format!("{other}{r}"), tone));
            }
        }
    }
    for (from, to) in CODA_CONFUSIONS {
        // The stem must end in a vowel, so "n" never matches the tail of "ng" or "nh".
        if let Some(stem) = rime.strip_suffix(from)
            && !stem.is_empty()
            && stem
                .chars()
                .next_back()
                .is_some_and(|c| is_vowel(c) || is_modified_vowel(c))
        {
            forms.push((format!("{onset}{stem}{to}"), tone));
        }
    }
    if let Some(stem) = base.strip_suffix('i') {
        forms.push((format!("{stem}y"), tone));
    } else if let Some(stem) = base.strip_suffix('y') {
        forms.push((format!("{stem}i"), tone));
    }

    forms
        .into_iter()
        .filter_map(|(b, t)| {
            let chars: Vec<char> = b.chars().collect();
            let st: Stripped = chars.iter().map(|&c| (c, None)).collect();
            let spelled = match t {
                Some(t) => put_tone(&st, t, tone_index(&chars, false)?),
                None => chars,
            };
            is_valid_syllable(&spelled).then(|| (syllable_key(&spelled), spelled))
        })
        .collect()
}

/// Lowercase Vietnamese-looking words with their keys, in order, for dictionary rules.
fn keyed_words(src: &[char], toks: &[Tok]) -> Vec<(usize, Span, String)> {
    toks.iter()
        .enumerate()
        .filter(|(_, t)| t.kind == Kind::Word)
        .map(|(i, t)| {
            (
                i,
                Span::new(t.start, t.end),
                syllable_key(&src[t.start..t.end]),
            )
        })
        .collect()
}

fn rule_unknown_syllable(src: &[char], toks: &[Tok], dict: &Dictionary) -> Vec<Lint> {
    let mut out = Vec::new();
    for (span, w) in words(src, toks) {
        // Names, abbreviations, foreign words and unaccented text are not judged.
        if !w.iter().all(|c| c.is_lowercase() || is_combining(*c))
            || !looks_vietnamese(&strip(w))
            || !is_valid_syllable(w)
            || dict.syllables.contains(&syllable_key(w))
        {
            continue;
        }
        let suggestions: Vec<Suggestion> = sound_alikes(w)
            .into_iter()
            .filter(|(key, _)| dict.syllables.contains(key))
            .map(|(_, spelled)| Suggestion::ReplaceWith(spelled))
            .collect();
        out.push(lint(
            span,
            LintKind::Spelling,
            format!(
                "Không có âm tiết \"{}\" trong từ điển.",
                w.iter().collect::<String>()
            ),
            suggestions,
        ));
    }
    out
}

/// A syllable that the dictionary only knows inside longer words ("giãi" in "giãi bày"), used
/// here outside all of them. Free-standing words ("hai", "ra") are never judged this way: on
/// the UD treebank, swapping sound-alikes into those produced only false alarms.
fn rule_stray_syllable(src: &[char], toks: &[Tok], dict: &Dictionary) -> Vec<Lint> {
    let ws = keyed_words(src, toks);
    let adjacent = |a: usize, b: usize| {
        ws[b].0 == ws[a].0 + 2 && {
            let sep = toks[ws[a].0 + 1];
            sep.kind == Kind::Space && sep.end - sep.start == 1
        }
    };
    // Whether words[from..to] is a dictionary word of 2 to 4 syllables.
    let is_word = |from: usize, to: usize| {
        (from..to - 1).all(|i| adjacent(i, i + 1)) && {
            let keys: Vec<&str> = ws[from..to].iter().map(|w| w.2.as_str()).collect();
            dict.words.contains(&keys.join(" "))
        }
    };
    let mut out = Vec::new();
    for k in 0..ws.len() {
        let (span, key) = (ws[k].1, &ws[k].2);
        let w = &src[span.start..span.end];
        // Unaccented tokens are too often foreign words ("jean", "com") to judge.
        if !w.iter().all(|c| c.is_lowercase() || is_combining(*c))
            || !looks_vietnamese(&strip(w))
            || !dict.syllables.contains(key)
            || dict.single.contains(key)
        {
            continue;
        }
        let in_a_word = (2..=4usize).any(|n| {
            (k.saturating_sub(n - 1)..=k)
                .any(|from| from + n <= ws.len() && is_word(from, from + n))
        });
        // A misspelled neighbour is reported on its own; it is why no word matched here.
        let unknown = |n: usize| !dict.syllables.contains(&ws[n].2);
        let beside_unknown = k > 0 && adjacent(k - 1, k) && unknown(k - 1)
            || k + 1 < ws.len() && adjacent(k, k + 1) && unknown(k + 1);
        if in_a_word || beside_unknown {
            continue;
        }
        // Prefer a sound-alike that makes a word with a neighbour.
        let fits = |alt: &str| {
            k > 0 && adjacent(k - 1, k) && dict.words.contains(&format!("{} {alt}", ws[k - 1].2))
                || k + 1 < ws.len()
                    && adjacent(k, k + 1)
                    && dict.words.contains(&format!("{alt} {}", ws[k + 1].2))
        };
        let suggestions: Vec<Suggestion> = sound_alikes(w)
            .into_iter()
            .filter(|(alt, _)| fits(alt))
            .map(|(_, spelled)| Suggestion::ReplaceWith(spelled))
            .collect();
        out.push(lint(
            span,
            LintKind::Spelling,
            format!(
                "\"{}\" chỉ xuất hiện trong từ ghép, nhưng ở đây không tạo thành từ nào trong từ điển.",
                w.iter().collect::<String>()
            ),
            suggestions,
        ));
    }
    out
}

/// Occurrences of table phrases: words separated by single spaces, compared case-insensitively
/// in NFC. Yields the matched span and the table entry.
fn phrase_matches<'t>(src: &[char], toks: &[Tok], table: &'t [Phrase]) -> Vec<(Span, &'t Phrase)> {
    let mut out = Vec::new();
    let word_toks: Vec<(usize, &Tok)> = toks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind == Kind::Word)
        .collect();
    let lowered: Vec<String> = word_toks
        .iter()
        .map(|(_, t)| nfc_lower(&src[t.start..t.end]))
        .collect();
    // Entries indexed by their first word, so each token only tries the phrases it can start.
    let split: Vec<Vec<String>> = table
        .iter()
        .map(|e| e.0.split(' ').map(str::to_lowercase).collect())
        .collect();
    let mut by_first: std::collections::HashMap<&str, Vec<usize>> =
        std::collections::HashMap::new();
    for (n, parts) in split.iter().enumerate() {
        by_first.entry(parts[0].as_str()).or_default().push(n);
    }
    for (k, &(i, first)) in word_toks.iter().enumerate() {
        for &e in by_first
            .get(lowered[k].as_str())
            .map_or(&[][..], Vec::as_slice)
        {
            let (entry, parts) = (&table[e], &split[e]);
            let fits = parts.iter().enumerate().all(|(n, part)| {
                word_toks.get(k + n).is_some_and(|&(j, _)| {
                    // Consecutive words must be separated by exactly one space.
                    let adjacent = n == 0 || {
                        let sep = toks[j - 1];
                        j == i + 2 * n && sep.kind == Kind::Space && sep.end - sep.start == 1
                    };
                    adjacent && lowered[k + n] == *part
                })
            });
            if !fits {
                continue;
            }
            let next = lowered.get(k + parts.len()).map(String::as_str);
            if next.is_some_and(|n| entry.2.contains(&n)) {
                continue;
            }
            let last = word_toks[k + parts.len() - 1].1;
            out.push((Span::new(first.start, last.end), entry));
        }
    }
    out
}

fn rule_common_misspellings(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    phrase_matches(src, toks, MISSPELLINGS)
        .into_iter()
        .map(|(span, (wrong, right, _))| {
            lint(
                span,
                LintKind::Nonstandard,
                format!("Sai chính tả: \"{wrong}\" nên viết là \"{right}\"."),
                vec![Suggestion::replace_with_match_case(
                    right.chars().collect(),
                    &src[span.start..span.end],
                )],
            )
        })
        .collect()
}

fn rule_redundant_phrase(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    phrase_matches(src, toks, REDUNDANT)
        .into_iter()
        .map(|(span, (wordy, short, _))| {
            lint(
                span,
                LintKind::Redundancy,
                format!("Thừa từ: \"{wordy}\" có thể viết gọn là \"{short}\"."),
                vec![Suggestion::replace_with_match_case(
                    short.chars().collect(),
                    &src[span.start..span.end],
                )],
            )
        })
        .collect()
}

fn rule_proper_noun(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (span, (name, _, _)) in phrase_matches(src, toks, PROPER_NOUNS) {
        // Uppercase the first letter of each word the name capitalises; other words keep the
        // writer's case ("Tiếng việt" at a sentence start becomes "Tiếng Việt").
        let mut fixed: Vec<char> = src[span.start..span.end].to_vec();
        // Decomposed text is left to the `nfc` rule; offsets below assume one char per letter.
        if fixed.len() != name.chars().count() {
            continue;
        }
        let mut at = 0;
        for word in name.split(' ') {
            if word.chars().next().is_some_and(char::is_uppercase) && fixed[at].is_lowercase() {
                let up: Vec<char> = fixed[at].to_uppercase().collect();
                fixed.splice(at..at + 1, up);
            }
            at += word.chars().count() + 1;
        }
        if fixed != src[span.start..span.end] {
            out.push(lint(
                span,
                LintKind::Capitalization,
                format!("Tên riêng cần viết hoa: \"{name}\"."),
                vec![Suggestion::ReplaceWith(fixed)],
            ));
        }
    }
    out
}

fn rule_teencode(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    // Abbreviations are only judged inside text that is otherwise Vietnamese.
    if !words(src, toks).any(|(_, w)| looks_vietnamese(&strip(w))) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (span, w) in words(src, toks) {
        let word: String = w.iter().collect::<String>().nfc().collect();
        if let Some((_, full)) = TEENCODE.iter().find(|(t, _)| *t == word) {
            out.push(lint(
                span,
                LintKind::Nonstandard,
                format!("\"{word}\" là cách viết tắt khi nhắn tin; nên viết \"{full}\"."),
                vec![Suggestion::ReplaceWith(full.chars().collect())],
            ));
        }
    }
    out
}

/// Onsets after which a lone "i" and "y" are interchangeable ("kĩ"/"kỹ", "lí"/"lý").
const IY_ONSETS: &[&str] = &["h", "k", "l", "m", "s", "qu"];

fn rule_iy_consistency(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    // (onset, tone) -> occurrences written with i / with y. Toneless syllables are skipped:
    // "ti vi" and "công ty" are different words, not variants.
    type Seen = ((String, char), Vec<Span>, Vec<Span>);
    let mut seen: Vec<Seen> = Vec::new();
    for (span, w) in words(src, toks) {
        let st = strip(w);
        let base: String = bases(&st).iter().map(|c| lower(*c)).collect();
        let Some(tone) = st.iter().find_map(|(_, t)| *t) else {
            continue;
        };
        let Some((cut, _)) = base.char_indices().next_back() else {
            continue;
        };
        let (onset, vowel) = base.split_at(cut);
        if !IY_ONSETS.contains(&onset) || !matches!(vowel, "i" | "y") {
            continue;
        }
        let key = (onset.to_string(), tone);
        let entry = match seen.iter_mut().find(|e| e.0 == key) {
            Some(e) => e,
            None => {
                seen.push((key, Vec::new(), Vec::new()));
                seen.last_mut().expect("just pushed")
            }
        };
        if vowel == "i" {
            entry.1.push(span);
        } else {
            entry.2.push(span);
        }
    }
    let mut out = Vec::new();
    for (_, with_i, with_y) in seen {
        if with_i.is_empty() || with_y.is_empty() {
            continue;
        }
        // The less frequent spelling is flagged; on a tie, "y" is kept.
        let (minority, to) = if with_i.len() <= with_y.len() {
            (with_i, 'y')
        } else {
            (with_y, 'i')
        };
        for span in minority {
            let st = strip(&src[span.start..span.end]);
            let last = st.len() - 1;
            let (old, tone) = st[last];
            let new = if old.is_uppercase() {
                to.to_ascii_uppercase()
            } else {
                to
            };
            let mut fixed: Vec<char> = src[span.start..span.end]
                .iter()
                .collect::<String>()
                .nfc()
                .collect();
            let n = fixed.len();
            fixed[n - 1] = with_tone(new, tone);
            out.push(lint(
                span,
                LintKind::Style,
                "Văn bản dùng lẫn lộn \"i\" và \"y\" cho cùng một âm tiết; nên thống nhất một cách viết.",
                vec![Suggestion::ReplaceWith(fixed)],
            ));
        }
    }
    out.sort_by_key(|l| l.span.start);
    out
}

fn rule_number_format(src: &[char]) -> Vec<Lint> {
    let mut out = Vec::new();
    let digit = |i: usize| src.get(i).is_some_and(char::is_ascii_digit);
    let mut i = 0;
    while i < src.len() {
        if !digit(i) || i > 0 && (digit(i - 1) || matches!(src[i - 1], '.' | ',')) {
            i += 1;
            continue;
        }
        let mut j = i;
        while digit(j) {
            j += 1;
        }
        // "1,234,567": English thousands separators. One group ("1,234") could be a decimal.
        let mut groups = 0;
        let mut k = j;
        while j - i <= 3
            && src.get(k) == Some(&',')
            && digit(k + 1)
            && digit(k + 2)
            && digit(k + 3)
            && !digit(k + 4)
        {
            groups += 1;
            k += 4;
        }
        if groups >= 2 && !matches!(src.get(k), Some('.' | ',')) {
            let fixed: Vec<char> = src[i..k]
                .iter()
                .map(|c| if *c == ',' { '.' } else { *c })
                .collect();
            out.push(lint(
                Span::new(i, k),
                LintKind::Formatting,
                "Tiếng Việt dùng dấu chấm để tách hàng nghìn (1.234.567) và dấu phẩy cho phần thập phân.",
                vec![Suggestion::ReplaceWith(fixed)],
            ));
            i = k;
            continue;
        }
        if src.get(j) == Some(&' ') && src.get(j + 1) == Some(&'%') {
            out.push(lint(
                Span::new(j, j + 1),
                LintKind::Formatting,
                "Không để khoảng trắng giữa số và dấu %.",
                vec![Suggestion::Remove],
            ));
        }
        i = j.max(i + 1);
    }
    out
}

const MAX_SENTENCE_WORDS: usize = 70;

fn rule_sentence_length(src: &[char], toks: &[Tok]) -> Vec<Lint> {
    let mut out = Vec::new();
    let (mut count, mut start, mut end) = (0, None, 0);
    let mut flush = |count: usize, start: Option<usize>, end: usize| {
        if let Some(s) = start
            && count > MAX_SENTENCE_WORDS
        {
            out.push(lint(
                Span::new(s, end),
                LintKind::Readability,
                format!("Câu dài {count} tiếng (nên dưới {MAX_SENTENCE_WORDS}); hãy tách thành các câu ngắn hơn."),
                Vec::new(),
            ));
        }
    };
    for t in toks {
        match t.kind {
            Kind::Word => {
                count += 1;
                start.get_or_insert(t.start);
                end = t.end;
            }
            Kind::Punct if matches!(src[t.start], '.' | '!' | '?' | '…') => {
                flush(count, start, end);
                (count, start) = (0, None);
            }
            Kind::Newline => {
                flush(count, start, end);
                (count, start) = (0, None);
            }
            _ => {}
        }
    }
    flush(count, start, end);
    out
}

// ---------------------------------------------------------------------------------------------
// Linter
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Linter {
    pub tone_style: ToneStyle,
    disabled: HashSet<&'static str>,
    dictionary: Option<std::sync::Arc<Dictionary>>,
}

impl Linter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_tone_style(mut self, style: ToneStyle) -> Self {
        self.tone_style = style;
        self
    }

    /// Enable the dictionary rules (`unknown_syllable`, `stray_syllable`).
    pub fn with_dictionary(mut self, dictionary: std::sync::Arc<Dictionary>) -> Self {
        self.dictionary = Some(dictionary);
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
        if on("proper_noun") {
            out.extend(tag("proper_noun", rule_proper_noun(src, &toks)));
        }
        if on("teencode") {
            out.extend(tag("teencode", rule_teencode(src, &toks)));
        }
        if on("iy_consistency") {
            out.extend(tag("iy_consistency", rule_iy_consistency(src, &toks)));
        }
        if on("number_format") {
            out.extend(tag("number_format", rule_number_format(src)));
        }
        if on("redundant_phrase") {
            out.extend(tag("redundant_phrase", rule_redundant_phrase(src, &toks)));
        }
        if on("sentence_length") {
            out.extend(tag("sentence_length", rule_sentence_length(src, &toks)));
        }
        if let Some(dict) = &self.dictionary {
            if on("unknown_syllable") {
                out.extend(tag(
                    "unknown_syllable",
                    rule_unknown_syllable(src, &toks, dict),
                ));
            }
            if on("stray_syllable") {
                out.extend(tag("stray_syllable", rule_stray_syllable(src, &toks, dict)));
            }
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

    fn rules(text: &str) -> Vec<&'static str> {
        let src: Vec<char> = text.chars().collect();
        let tagged = Linter::new().lint_tagged(&src);
        tagged.into_iter().map(|(r, _)| r).collect()
    }

    #[test]
    fn misspelling_table_is_consistent() {
        for (wrong, right, _) in MISSPELLINGS {
            assert_ne!(wrong, right);
            // A correction must itself be clean, or fixing would never converge.
            assert_eq!(
                rules(right),
                [] as [&str; 0],
                "correction is flagged: {right}"
            );
            assert_eq!(
                MISSPELLINGS.iter().filter(|m| m.0 == *wrong).count(),
                1,
                "duplicate: {wrong}"
            );
        }
    }

    #[test]
    fn common_misspellings_respect_context() {
        assert_eq!(
            fixed("Chúng tôi chia sẽ kinh nghiệm, hổ trợ và giãi quyết vấn đề."),
            "Chúng tôi chia sẻ kinh nghiệm, hỗ trợ và giải quyết vấn đề."
        );
        assert_eq!(
            fixed("Lãi xuất tăng, năng xuất giảm."),
            "Lãi suất tăng, năng suất giảm."
        );
        assert_eq!(
            rules("Thành công xuất sắc, khả năng xuất khẩu, tôi cũng cố gắng."),
            [] as [&str; 0]
        );
    }

    #[test]
    fn names_abbreviations_and_numbers() {
        assert_eq!(
            fixed("Tôi học tiếng nhật ở hà nội, việt nam."),
            "Tôi học tiếng Nhật ở Hà Nội, Việt Nam."
        );
        assert_eq!(
            rules("Tiếng Việt, tiếng anh ấy nói, Hà Nội."),
            [] as [&str; 0]
        );
        assert_eq!(
            fixed("Mình ko đi dc, nhìu việc quá."),
            "Mình không đi được, nhiều việc quá."
        );
        assert_eq!(rules("I have a dc motor and ko."), [] as [&str; 0]);
        assert_eq!(
            fixed("Dân số 1,234,567 người, tăng 5 %."),
            "Dân số 1.234.567 người, tăng 5%."
        );
        assert_eq!(
            rules("Giá 1,234 đồng; tỉ lệ 3,5%; 12.000.000 đồng."),
            [] as [&str; 0]
        );
        assert_eq!(
            fixed("Dự án tái cấu trúc lại là tối ưu nhất."),
            "Dự án tái cấu trúc là tối ưu."
        );
    }

    #[test]
    fn i_y_spellings_are_made_consistent() {
        assert_eq!(
            fixed("Kỹ thuật tốt, kỹ năng tốt, nhưng kĩ sư ít."),
            "Kỹ thuật tốt, kỹ năng tốt, nhưng kỹ sư ít."
        );
        // Different tones or toneless syllables are different words.
        assert_eq!(
            rules("Công ty mua ti vi, kỹ sư kỉ niệm, lý do."),
            [] as [&str; 0]
        );
    }

    #[test]
    fn long_sentences_are_flagged() {
        let long = format!("Tôi {} đi.", "rất ".repeat(70).trim_end());
        assert_eq!(rules(&long), ["sentence_length"]);
        assert_eq!(rules("Tôi rất vui."), [] as [&str; 0]);
    }

    fn dict_rules(text: &str) -> Vec<(&'static str, String)> {
        let dict = Dictionary::parse(
            "4\ngiải\nquyết\ngiải quyết\ngiãi bày\ntôi\nsẽ\nhóa\nvăn hóa\ntriển lãm/AB\n# comment\nbày\n",
        );
        let linter = Linter::new().with_dictionary(std::sync::Arc::new(dict));
        let src: Vec<char> = text.chars().collect();
        linter
            .lint_tagged(&src)
            .into_iter()
            .filter(|(r, _)| matches!(*r, "unknown_syllable" | "stray_syllable"))
            .map(|(r, l)| (r, apply_first_suggestions(text, &[l])))
            .collect()
    }

    #[test]
    fn dictionary_rules() {
        // "giãi" exists only in "giãi bày"; next to "quyết" the sound-alike "giải" makes a word.
        assert_eq!(
            dict_rules("tôi sẽ giãi quyết"),
            [("stray_syllable", "tôi sẽ giải quyết".to_string())]
        );
        assert_eq!(dict_rules("tôi sẽ giãi bày, giải quyết"), []);
        // "triễn" is in no entry; "triển" is.
        assert_eq!(
            dict_rules("triễn lãm"),
            [("unknown_syllable", "triển lãm".to_string())]
        );
        // Tone placement and capitalised names do not matter.
        assert_eq!(dict_rules("văn hoá Trĩu"), []);
    }

    #[test]
    fn english_sentences_in_vietnamese_documents_are_not_telex() {
        assert_eq!(
            rules("Tôi viết mã.\nThis keeps the bees and sees feet."),
            [] as [&str; 0]
        );
        assert_eq!(fixed("Tôi yêu Vieetj Nam"), "Tôi yêu Việt Nam");
    }

    #[test]
    fn loanwords_are_not_judged_as_syllables() {
        // Found on the UD Vietnamese treebank.
        assert_eq!(
            rules("Đoàn êkip đi 5 kilômet đến Genève, đèn néon sáng, khum tay lại."),
            [] as [&str; 0]
        );
        assert_eq!(rules("Con chuôt chạy."), ["invalid_tone"]);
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
        assert_eq!(Linter::rules().len(), 19);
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
