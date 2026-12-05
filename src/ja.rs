//! Japanese lint rules.
//!
//! Japanese has no word boundaries, so rules that depend on grammar run on Lindera (IPADIC)
//! morphemes. Rules about punctuation, character width and spelling variants work on characters.

use std::collections::HashSet;

use lindera::analysis::tokenizer::Tokenizer;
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
        name: "i_nuki",
        description: "い抜き言葉（してる→している、見てます→見ています）を検出します。",
    },
    RuleInfo {
        name: "sa_ire",
        description: "さ入れ言葉（読まさせる→読ませる）を検出します。",
    },
    RuleInfo {
        name: "tari_tari",
        description: "「〜たり〜たりする」の片方が欠けている文を検出します。",
    },
    RuleInfo {
        name: "doubled_joshi",
        description: "一文中で同じ助詞が近接して繰り返される箇所（私は彼は…）を検出します。",
    },
    RuleInfo {
        name: "no_chain",
        description: "助詞「の」が3回以上連続する箇所（AのBのCのD）を検出します。",
    },
    RuleInfo {
        name: "doubled_conjunction",
        description: "連続する文が同じ接続詞で始まる箇所を検出します。",
    },
    RuleInfo {
        name: "redundant",
        description: "冗長表現（することができる、〜を行う）と重言（まず最初に、違和感を感じる）を検出します。",
    },
    RuleInfo {
        name: "double_negative",
        description: "二重否定（なくはない、ないわけではない）を検出します。",
    },
    RuleInfo {
        name: "kana_preferred",
        description: "ひらがなで書くのが一般的な語（する事→すること、下さい→ください、出来る→できる）を検出します。",
    },
    RuleInfo {
        name: "okurigana",
        description: "本則と異なる送り仮名（行なう→行う、表わす→表す）を検出します。",
    },
    RuleInfo {
        name: "bracket_pairs",
        description: "対応していない全角かっこ（「」『』（）【】）を検出します。",
    },
    RuleInfo {
        name: "platform_dependent",
        description: "機種依存文字（①、㈱、㎝、Ⅲ など）を検出します。",
    },
    RuleInfo {
        name: "latin_spacing",
        description: "和文と英数字の間のスペースの有無が文書内で混在している箇所を検出します。",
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

/// Vietnamese explanation of a rule, for learners of Japanese. Covers every rule in [`RULES`].
pub fn explain_vi(rule: &str) -> Option<&'static str> {
    Some(match rule {
        "ra_nuki" => {
            "Lỗi \"bỏ ら\": thể khả năng của động từ nhóm 2 và 来る phải là 〜られる (食べられる, 見られる, 来られる). Dạng 食べれる chỉ dùng khi nói chuyện thân mật."
        }
        "double_particle" => "Trợ từ bị gõ lặp hai lần liền nhau; hãy xóa một cái.",
        "double_keigo" => {
            "Kính ngữ kép: đã dùng một dạng tôn kính (お〜になる, おっしゃる…) thì không thêm 〜られる nữa."
        }
        "desu_masu_mix" => {
            "Trong một văn bản chỉ dùng một thể: thể lịch sự (です・ます) hoặc thể thường (だ・である), không trộn lẫn."
        }
        "i_nuki" => {
            "Lỗi \"bỏ い\": 〜てる, 〜てます là dạng nói; khi viết phải là 〜ている, 〜ています."
        }
        "sa_ire" => {
            "Lỗi \"thừa さ\": động từ nhóm 1 ở thể sai khiến là 〜せる (読ませる), không phải 〜させる; chỉ nhóm 2 mới dùng 〜させる (食べさせる)."
        }
        "tari_tari" => {
            "Mẫu liệt kê hành động là 〜たり〜たりする: động từ cuối cũng phải ở dạng たり rồi mới đến する."
        }
        "doubled_joshi" => {
            "Cùng một trợ từ xuất hiện hai lần sát nhau trong một câu làm câu khó hiểu; hãy đổi trợ từ hoặc tách câu."
        }
        "no_chain" => {
            "Nối quá nhiều の liên tiếp (A の B の C の D) làm câu rối; hãy diễn đạt lại, ví dụ dùng における hoặc tách thành mệnh đề."
        }
        "doubled_conjunction" => {
            "Hai câu liền nhau cùng mở đầu bằng một liên từ; hãy đổi liên từ (ví dụ しかし → ところが) hoặc gộp câu."
        }
        "redundant" => {
            "Diễn đạt thừa: することができる → できる, 確認を行う → 確認する; hoặc trùng nghĩa (まず最初に = \"đầu tiên trước hết\")."
        }
        "double_negative" => {
            "Phủ định kép (〜なくはない, 〜ないわけではない) dễ gây hiểu nhầm; nên viết thành câu khẳng định."
        }
        "kana_preferred" => {
            "Danh từ hình thức (こと, とき, ところ, もの) và trợ động từ (ください, いただく, できる, いたします) theo thông lệ viết bằng hiragana, không viết kanji."
        }
        "okurigana" => {
            "Okurigana (phần kana theo sau kanji) không đúng quy tắc chuẩn: 行う (không phải 行なう), 表す (không phải 表わす)."
        }
        "bracket_pairs" => "Dấu ngoặc mở và đóng không khớp nhau.",
        "platform_dependent" => {
            "Ký tự phụ thuộc môi trường (①, ㈱, ㎝, Ⅲ) có thể hiển thị sai trên máy khác; nên viết bằng ký tự thường."
        }
        "latin_spacing" => {
            "Trong văn bản này, chỗ thì có khoảng trắng giữa chữ Nhật và chữ Latin/số, chỗ thì không; hãy thống nhất một kiểu."
        }
        "ascii_punct" => {
            "Trong câu tiếng Nhật dùng dấu câu toàn độ rộng: 、 。 ！ ？ thay cho , . ! ?"
        }
        "sentence_length" => {
            "Câu dài quá 100 ký tự; văn bản tiếng Nhật dễ đọc thường giữ mỗi câu một ý."
        }
        "max_ten" => "Một câu có quá nhiều dấu 、 thường là câu ôm nhiều ý; nên tách câu.",
        "fullwidth_alnum" => {
            "Chữ Latin và chữ số viết nửa độ rộng (ABC123), không viết toàn độ rộng (ＡＢＣ１２３)."
        }
        "halfwidth_kana" => {
            "Katakana nửa độ rộng (ｶﾀｶﾅ) khó đọc và dễ lỗi hiển thị; hãy dùng katakana toàn độ rộng."
        }
        "variant_spelling" => {
            "Cùng một từ được viết theo hai cách trong văn bản (サーバー / サーバ); hãy thống nhất một cách."
        }
        _ => return None,
    })
}

/// One morpheme with char-based span and the IPADIC fields the rules need.
#[derive(Debug, Clone)]
pub struct Morph<'a> {
    pub span: Span,
    /// A slice of the analysed text.
    pub surface: &'a str,
    pub pos: &'static str,
    pub pos1: &'static str,
    pub ctype: &'static str,
    pub cform: &'static str,
    pub base: &'static str,
}

/// The IPADIC files that segmentation needs, and the part of Fumint's own table of word
/// details (see build.rs), all built at compile time.
macro_rules! out {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name))
    };
}
static TRIE: &[u8] = out!("lindera-ipadic/dict.trie");
static VALS_IDX: &[u8] = out!("lindera-ipadic/dict.valsidx");
static VALS: &[u8] = out!("lindera-ipadic/dict.vals");
static MATRIX: &[u8] = out!("lindera-ipadic/matrix.mtx");
static CHAR_DEF: &[u8] = out!("lindera-ipadic/char_def.bin");
static UNKNOWN: &[u8] = out!("lindera-ipadic/unk.bin");
static METADATA: &[u8] = out!("lindera-ipadic/metadata.json");
static TAGS: &str = include_str!(concat!(env!("OUT_DIR"), "/fumint-tags.txt"));
static ENTRIES: &[u8] = out!("fumint-entries.bin");
static BASES: &[u8] = out!("fumint-bases.bin");

/// IPADIC without the word details, which Fumint reads from its own table instead.
fn dictionary() -> lindera::LinderaResult<lindera::dictionary::Dictionary> {
    use lindera::dictionary::core::{
        character_definition::CharacterDefinition, connection_cost_matrix::ConnectionCostMatrix,
        metadata::Metadata, prefix_dictionary::PrefixDictionary,
        unknown_dictionary::UnknownDictionary,
    };
    use std::sync::Arc;
    const NONE: &[u8] = &[];
    Ok(lindera::dictionary::Dictionary {
        prefix_dictionary: Arc::new(PrefixDictionary::load(TRIE, VALS_IDX, VALS, NONE, NONE)?),
        connection_cost_matrix: Arc::new(ConnectionCostMatrix::load(MATRIX)?),
        character_definition: Arc::new(CharacterDefinition::load(CHAR_DEF)?),
        unknown_dictionary: Arc::new(UnknownDictionary::load(UNKNOWN)?),
        metadata: Arc::new(Metadata::load(METADATA)?),
    })
}

/// `pos, pos1, ctype, cform` for each tag line of the table.
fn tags() -> &'static [[&'static str; 4]] {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<[&'static str; 4]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        TAGS.lines()
            .map(|l| {
                let mut f = l.split('\t');
                std::array::from_fn(|_| f.next().unwrap_or("*"))
            })
            .collect()
    })
}

/// `pos, pos1, ctype, cform, base` of a word of the dictionary.
fn known(word: usize) -> Option<[&'static str; 5]> {
    let e = ENTRIES.get(word * 6..word * 6 + 6)?;
    let [p, p1, ct, cf] = *tags().get(usize::from(u16::from_le_bytes([e[0], e[1]])))?;
    let at = u32::from_le_bytes([e[2], e[3], e[4], e[5]]) as usize;
    let rest = BASES.get(at..)?;
    let end = rest.iter().position(|b| *b == 0)?;
    let base = std::str::from_utf8(&rest[..end]).ok()?;
    Some([p, p1, ct, cf, base])
}

/// One shared copy of each detail of a word the dictionary does not have, so a long document
/// holds pointers, not strings.
fn intern(s: &str) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    if s.is_empty() {
        return "";
    }
    let mut seen = SEEN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(&k) = seen.get(s) {
        return k;
    }
    let k: &'static str = Box::leak(s.into());
    seen.insert(k);
    k
}

fn analyze<'a>(tokenizer: &Tokenizer, text: &'a str) -> Result<Vec<Morph<'a>>, String> {
    let mut out = Vec::new();
    // Line by line, so the analyser's tokens for the whole text never exist at once. Spans are
    // char offsets; Lindera reports bytes, and tokens come in order, so one cursor converts.
    let mut line_char = 0usize;
    for line in text.split_inclusive('\n') {
        let (mut at_byte, mut at_char) = (0usize, 0usize);
        let mut to_char = |b: usize| {
            at_char += line[at_byte..b].chars().count();
            at_byte = b;
            line_char + at_char
        };
        for mut t in tokenizer.tokenize(line).map_err(|e| e.to_string())? {
            let start = to_char(t.byte_start);
            let end = to_char(t.byte_end);
            let surface = &line[t.byte_start..t.byte_end];
            let word = t.word_id;
            let [pos, pos1, ctype, cform, base] = match known(word.id() as usize)
                .filter(|_| word.is_system() && !word.is_unknown())
            {
                Some(d) => d,
                None => {
                    // An unknown word: its details come from the small unknown-word table.
                    // IPADIC: pos, pos1, pos2, pos3, conjugation type, conjugation form, base.
                    let mut d = t.details_iter();
                    let pos = intern(d.next().unwrap_or_default());
                    let pos1 = intern(d.next().unwrap_or_default());
                    let mut d = d.skip(2);
                    let ctype = intern(d.next().unwrap_or_default());
                    let cform = intern(d.next().unwrap_or_default());
                    let base = intern(d.next().unwrap_or_default());
                    [pos, pos1, ctype, cform, base]
                }
            };
            out.push(Morph {
                span: Span::new(start, end),
                surface,
                pos,
                pos1,
                ctype,
                cform,
                base,
            });
        }
        line_char += line.chars().count();
    }
    out.shrink_to_fit();
    Ok(out)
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
        let stem = match m.base {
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
fn classify(sentence: &[&Morph]) -> Option<(Style, Span)> {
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
            .find(|m| m.pos == "助動詞" && bases.contains(&m.base))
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
        match m.surface {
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
        if matches!(m.surface, "。" | "！" | "？" | "!" | "?" | "\n") {
            sentences.push(Vec::new());
        }
    }
    let classified: Vec<(Style, Span)> = sentences.iter().filter_map(|s| classify(s)).collect();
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
                // The stem is a verb stem (読み, 取り, 利用), never a phrase with particles in it.
                r"(?P<p>[おご])(?P<s>\p{Han}{1,2}[\p{Hiragana}--[はをがのにでともへ]]{0,2}|[\p{Hiragana}--[はをがのにでともへ]]{2,4})になられ(?P<e>る|ます|ました|ません|た|て|ない|れば)",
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

fn is_sentence_end(m: &Morph) -> bool {
    m.pos1 == "句点" || m.surface.contains('\n') || matches!(m.surface, "！" | "？" | "!" | "?")
}

/// Morphemes grouped into sentences (terminators excluded).
fn morph_sentences<'m, 'a>(morphs: &'m [Morph<'a>]) -> Vec<&'m [Morph<'a>]> {
    morphs
        .split(is_sentence_end)
        .filter(|s| !s.is_empty())
        .collect()
}

fn rule_i_nuki(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (i, m) in morphs.iter().enumerate() {
        if m.pos == "動詞" && m.pos1 == "非自立" && matches!(m.base, "てる" | "でる") {
            let mut fixed: Vec<char> = m.surface.chars().collect();
            fixed.insert(1, 'い');
            out.push(lint(
                m.span,
                LintKind::Style,
                "い抜き言葉です。書き言葉では「い」を入れてください。",
                vec![Suggestion::ReplaceWith(fixed)],
            ));
        } else if m.pos1 == "接続助詞"
            && matches!(m.surface, "て" | "で")
            && morphs
                .get(i + 1)
                .is_some_and(|n| n.base == "ます" && n.span.start == m.span.end)
        {
            out.push(lint(
                m.span,
                LintKind::Style,
                "い抜き言葉です。「います」としてください。",
                vec![Suggestion::InsertAfter(vec!['い'])],
            ));
        }
    }
    out
}

fn rule_sa_ire(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    for pair in morphs.windows(2) {
        let [a, b] = pair else { continue };
        if a.pos == "動詞"
            && a.ctype.starts_with("五段")
            && a.cform == "未然形"
            && b.base == "させる"
            && b.pos1 == "接尾"
            && a.span.end == b.span.start
        {
            out.push(lint(
                Span::new(b.span.start, b.span.start + 1),
                LintKind::Grammar,
                format!(
                    "さ入れ言葉です。五段動詞「{}」には「せる」を付けます。",
                    a.base
                ),
                vec![Suggestion::Remove],
            ));
        }
    }
    out
}

fn rule_tari_tari(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    let is_tari = |m: &Morph| m.pos1 == "並立助詞" && matches!(m.surface, "たり" | "だり");
    for s in morph_sentences(morphs) {
        let tari: Vec<usize> = (0..s.len()).filter(|&i| is_tari(&s[i])).collect();
        let [at] = tari.as_slice() else { continue };
        // 「〜たりする」「〜たりもする」 with a single たり gives one example and is fine. The
        // error is a second action listed without its own たり: 「見たり、本を読む」.
        let rest = &s[at + 1..];
        let closes = rest
            .iter()
            .find(|m| !matches!(m.pos, "助詞" | "記号"))
            .is_none_or(|m| {
                m.base == "する" || m.pos != "動詞" && rest.iter().all(|r| r.pos != "動詞")
            });
        let another_verb = rest
            .iter()
            .any(|m| m.pos == "動詞" && m.pos1 == "自立" && m.base != "する");
        if !closes && another_verb {
            out.push(lint(
                s[*at].span,
                LintKind::Grammar,
                "「〜たり」は「〜たり〜たりする」のように繰り返して使います。",
                Vec::new(),
            ));
        }
    }
    out
}

fn rule_doubled_joshi(morphs: &[Morph]) -> Vec<Lint> {
    const ALLOW: [&str; 6] = ["の", "を", "て", "も", "や", "か"];
    let mut out = Vec::new();
    for s in morph_sentences(morphs) {
        // Adjacent particles form one unit ("には", "では"), as does copula "で" + particle.
        let mut units: Vec<(String, Span, bool)> = Vec::new();
        let mut i = 0;
        while i < s.len() {
            let m = &s[i];
            let joins = |m: &Morph| m.pos == "助詞" || (m.pos == "助動詞" && m.surface == "で");
            if joins(m) {
                let mut j = i;
                let mut key = String::new();
                while j < s.len()
                    && joins(&s[j])
                    && (j == i || s[j].span.start == s[j - 1].span.end)
                {
                    key.push_str(s[j].surface);
                    j += 1;
                }
                let single = j == i + 1;
                // Only case particles on a noun count; 「なくはない」「ではない」 are idioms.
                let checked = single
                    && i > 0
                    && s[i - 1].pos == "名詞"
                    && m.pos == "助詞"
                    && matches!(m.pos1, "格助詞" | "係助詞")
                    && !ALLOW.contains(&m.surface)
                    && m.surface != "と";
                units.push((key, Span::new(m.span.start, s[j - 1].span.end), checked));
                i = j;
            } else {
                if m.pos1 == "読点" || m.pos1 == "括弧開" || m.pos1 == "括弧閉" || m.surface == ","
                {
                    units.push((String::new(), m.span, false));
                }
                i += 1;
            }
        }
        for pair in units.windows(2) {
            let [a, b] = pair else { continue };
            if a.2 && b.2 && a.0 == b.0 {
                out.push(lint(
                    b.1,
                    LintKind::Readability,
                    format!("一文に助詞「{}」が続けて使われています。", b.0),
                    Vec::new(),
                ));
            }
        }
    }
    out
}

fn rule_no_chain(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    let mut count = 0;
    for m in morphs {
        if m.pos == "助詞" && m.pos1 == "連体化" && m.surface == "の" {
            count += 1;
            if count == 3 {
                out.push(lint(
                    m.span,
                    LintKind::Readability,
                    "助詞「の」が3回続いています。言い換えを検討してください。",
                    Vec::new(),
                ));
            }
        } else if !matches!(m.pos, "名詞" | "接頭詞") {
            count = 0;
        }
    }
    out
}

fn rule_doubled_conjunction(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    let mut prev: Option<&str> = None;
    for s in morph_sentences(morphs) {
        let first = s.iter().find(|m| !m.surface.trim().is_empty());
        let conj = first.filter(|m| m.pos == "接続詞");
        if let (Some(m), Some(p)) = (conj, prev)
            && m.surface == p
        {
            out.push(lint(
                m.span,
                LintKind::Repetition,
                format!("接続詞「{}」が連続する文で使われています。", m.surface),
                Vec::new(),
            ));
        }
        prev = conj.map(|m| m.surface);
    }
    out
}

/// 重言: `(redundant, replacement)`.
const TAUTOLOGIES: &[(&str, &str)] = &[
    ("まず最初に", "最初に"),
    ("まずはじめに", "はじめに"),
    ("一番最初", "最初"),
    ("一番最後", "最後"),
    ("後で後悔", "後悔"),
    ("必ず必要", "必要"),
    ("違和感を感じ", "違和感を覚え"),
    ("被害を被", "被害を受け"),
    ("頭痛が痛い", "頭が痛い"),
    ("従来から", "従来"),
    ("過半数を超え", "半数を超え"),
    ("あらかじめ予約", "予約"),
    ("予め予約", "予約"),
    ("色が変色", "変色"),
    ("馬から落馬", "落馬"),
    ("射程距離", "射程"),
    ("製造メーカー", "メーカー"),
    ("今現在", "現在"),
    ("日本に来日", "来日"),
    ("犯罪を犯", "罪を犯"),
    ("炎天下の下", "炎天下"),
    ("余分な贅肉", "贅肉"),
    ("お体をご自愛", "ご自愛"),
    ("思いがけないハプニング", "ハプニング"),
    ("することができ", "でき"),
];

struct Phrases {
    double_negative: Regex,
    nth_time: Regex,
}

impl Phrases {
    fn new() -> Self {
        Self {
            double_negative: Regex::new(
                "なく[はも]な|ない(?:こと|わけ|もの)(?:で)?[はも]な|ないと[はも]限らな|ないではな",
            )
            .expect("valid regex"),
            nth_time: Regex::new("第([0-9０-９一二三四五六七八九十百]+)回目").expect("valid regex"),
        }
    }
}

fn char_span(text: &str, start: usize, end: usize) -> Span {
    let s = text[..start].chars().count();
    Span::new(s, s + text[start..end].chars().count())
}

fn rule_redundant(text: &str, src: &[char], morphs: &[Morph], phrases: &Phrases) -> Vec<Lint> {
    let mut out = Vec::new();
    for (bad, good) in TAUTOLOGIES {
        let needle: Vec<char> = bad.chars().collect();
        for span in find_all(src, &needle, |_| false) {
            out.push(lint(
                span,
                LintKind::Redundancy,
                format!("「{bad}」は冗長な表現です。"),
                vec![Suggestion::ReplaceWith(good.chars().collect())],
            ));
        }
    }
    for c in phrases.nth_time.captures_iter(text) {
        let (m, n) = (c.get(0).expect("match"), &c[1]);
        out.push(lint(
            char_span(text, m.start(), m.end()),
            LintKind::Redundancy,
            "「第〜回目」は重言です。「第〜回」または「〜回目」としてください。",
            vec![
                Suggestion::ReplaceWith(format!("第{n}回").chars().collect()),
                Suggestion::ReplaceWith(format!("{n}回目").chars().collect()),
            ],
        ));
    }
    // 「確認を行う」→「確認する」. Skipped when the noun is modified, because the modifier
    // would need rewriting too (詳細な確認を行う → 詳細に確認する).
    for (i, w) in morphs.windows(3).enumerate() {
        let [noun, wo, verb] = w else { continue };
        let to = match verb.cform {
            "基本形" => "する",
            "連用形" | "連用タ接続" => "し",
            _ => continue,
        };
        let modified = i > 0
            && (matches!(morphs[i - 1].pos, "連体詞" | "形容詞" | "動詞" | "助動詞")
                || morphs[i - 1].pos1 == "連体化"
                || morphs[i - 1].pos == "名詞");
        if noun.pos1 == "サ変接続" && wo.surface == "を" && verb.base == "行う" && !modified
        {
            out.push(lint(
                Span::new(wo.span.start, verb.span.end),
                LintKind::Redundancy,
                format!(
                    "「{}を行う」は「{}する」と簡潔に書けます。",
                    noun.surface, noun.surface
                ),
                vec![Suggestion::ReplaceWith(to.chars().collect())],
            ));
        }
    }
    out
}

fn rule_double_negative(text: &str, phrases: &Phrases) -> Vec<Lint> {
    phrases
        .double_negative
        .find_iter(text)
        .map(|m| {
            lint(
                char_span(text, m.start(), m.end()),
                LintKind::Readability,
                "二重否定です。肯定文で書くと分かりやすくなります。",
                Vec::new(),
            )
        })
        .collect()
}

/// Formal nouns that are written in hiragana after a modifying clause.
const FORMAL_NOUNS: &[(&str, &str)] = &[
    ("事", "こと"),
    ("時", "とき"),
    ("所", "ところ"),
    ("物", "もの"),
    ("為", "ため"),
    ("訳", "わけ"),
    ("筈", "はず"),
    ("様", "よう"),
    ("通り", "とおり"),
];

/// Auxiliary verbs: `(base form, kanji stem, kana stem)`.
const KANA_VERBS: &[(&str, &str, &str)] = &[
    ("下さる", "下さ", "くださ"),
    ("頂く", "頂", "いただ"),
    ("致す", "致", "いた"),
    ("出来る", "出来", "でき"),
    ("居る", "居", "い"),
    ("有る", "有", "あ"),
];

/// Words usually written in hiragana, matched as whole morphemes.
const KANA_WORDS: &[(&str, &str)] = &[
    ("沢山", "たくさん"),
    ("殆ど", "ほとんど"),
    ("是非", "ぜひ"),
    ("何故", "なぜ"),
    ("勿論", "もちろん"),
    ("丁度", "ちょうど"),
    ("一旦", "いったん"),
    ("暫く", "しばらく"),
    ("予め", "あらかじめ"),
    ("有難う", "ありがとう"),
    ("宜しく", "よろしく"),
    ("但し", "ただし"),
    ("色々", "いろいろ"),
    ("貴方", "あなた"),
    ("此処", "ここ"),
    ("何処", "どこ"),
    ("或いは", "あるいは"),
    ("所謂", "いわゆる"),
    ("迄", "まで"),
];

fn rule_kana_preferred(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    let mut push = |span: Span, from: &str, to: &str| {
        out.push(lint(
            span,
            LintKind::Style,
            format!("「{from}」はひらがなで「{to}」と書くのが一般的です。"),
            vec![Suggestion::ReplaceWith(to.chars().collect())],
        ));
    };
    for (i, m) in morphs.iter().enumerate() {
        if m.pos == "名詞" && m.pos1 == "非自立" {
            // 「その時」「静かな所」 name a real time or place and keep their kanji; 「その事」
            // 「大事な事」 are formal nouns either way.
            let abstract_only = matches!(m.surface, "事" | "物");
            let after_clause = i > 0 && {
                let p = &morphs[i - 1];
                match p.pos {
                    "動詞" | "形容詞" => true,
                    "助動詞" => p.surface != "な" || abstract_only,
                    "連体詞" => abstract_only,
                    _ => false,
                }
            };
            if let Some((k, kana)) = FORMAL_NOUNS.iter().find(|(k, _)| *k == m.surface)
                && after_clause
            {
                push(m.span, k, kana);
            }
        } else if m.pos == "動詞" {
            if let Some((_, stem, kana)) = KANA_VERBS
                .iter()
                .find(|(base, stem, _)| *base == m.base && m.surface.starts_with(stem))
            {
                let n = stem.chars().count();
                push(Span::new(m.span.start, m.span.start + n), stem, kana);
            }
        } else if let Some((k, kana)) = KANA_WORDS.iter().find(|(k, _)| *k == m.surface) {
            push(m.span, k, kana);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Character rules
// ---------------------------------------------------------------------------------------------

/// Okurigana that differs from the 本則 of 「送り仮名の付け方」.
const OKURIGANA: &[(&str, &str)] = &[
    ("行な", "行"),
    ("表わ", "表"),
    ("現われ", "現れ"),
    ("著わ", "著"),
    ("断わ", "断"),
    ("賜わ", "賜"),
    ("少い", "少ない"),
    ("短かい", "短い"),
    ("新らし", "新し"),
    ("必らず", "必ず"),
    ("全たく", "全く"),
    ("恥かし", "恥ずかし"),
];

fn rule_okurigana(morphs: &[Morph]) -> Vec<Lint> {
    let mut out = Vec::new();
    for m in morphs {
        // Matching inside one inflecting word keeps 「銀行など」 from looking like 「行な…」.
        if !matches!(m.pos, "動詞" | "形容詞" | "副詞") {
            continue;
        }
        if let Some((bad, good)) = OKURIGANA.iter().find(|(bad, _)| m.surface.starts_with(bad)) {
            let n = bad.chars().count();
            out.push(lint(
                Span::new(m.span.start, m.span.start + n),
                LintKind::Spelling,
                format!("送り仮名は「{good}」が本則です。"),
                vec![Suggestion::ReplaceWith(good.chars().collect())],
            ));
        }
    }
    out
}

const BRACKETS: &[(char, char)] = &[
    ('「', '」'),
    ('『', '』'),
    ('（', '）'),
    ('【', '】'),
    ('〔', '〕'),
    ('［', '］'),
    ('〈', '〉'),
    ('《', '》'),
];

fn rule_bracket_pairs(src: &[char]) -> Vec<Lint> {
    let mut out = Vec::new();
    let mut stack: Vec<(usize, char)> = Vec::new();
    let unmatched = |i: usize, c: char| {
        lint(
            Span::new(i, i + 1),
            LintKind::Punctuation,
            format!("かっこ「{c}」が対応していません。"),
            Vec::new(),
        )
    };
    for (i, &c) in src.iter().enumerate() {
        // A blank line ends the paragraph; brackets do not span paragraphs.
        if c == '\n' && src.get(i + 1) == Some(&'\n') {
            out.extend(stack.drain(..).map(|(j, o)| unmatched(j, o)));
        } else if BRACKETS.iter().any(|(o, _)| *o == c) {
            stack.push((i, c));
        } else if let Some((open, _)) = BRACKETS.iter().find(|(_, cl)| *cl == c) {
            if stack.last().is_some_and(|(_, o)| o == open) {
                stack.pop();
            } else if let Some(pos) = stack.iter().rposition(|(_, o)| o == open) {
                out.extend(stack.drain(pos + 1..).map(|(j, o)| unmatched(j, o)));
                stack.pop();
            } else if !(c == '）'
                && i > 0
                && src[i - 1].is_alphanumeric()
                && !is_japanese(src[i - 1]))
            {
                // 「1）」 style list markers are fine.
                out.push(unmatched(i, c));
            }
        }
    }
    out.extend(stack.into_iter().map(|(j, o)| unmatched(j, o)));
    out.sort_by_key(|l| l.span.start);
    out
}

fn rule_platform_dependent(src: &[char]) -> Vec<Lint> {
    let mut out = Vec::new();
    for (i, &c) in src.iter().enumerate() {
        let circled =
            ('\u{2460}'..='\u{24FF}').contains(&c) || ('\u{2776}'..='\u{277F}').contains(&c);
        let convertible = ('\u{2160}'..='\u{217F}').contains(&c)
            || ('\u{3200}'..='\u{32FF}').contains(&c)
            || ('\u{3300}'..='\u{33FF}').contains(&c)
            || matches!(c, '№' | '℡');
        if !circled && !convertible {
            continue;
        }
        let plain: Vec<char> = c.nfkc().collect();
        let suggestions = if convertible && plain != [c] {
            vec![Suggestion::ReplaceWith(plain)]
        } else {
            Vec::new()
        };
        out.push(lint(
            Span::new(i, i + 1),
            LintKind::Formatting,
            format!("「{c}」は機種依存文字です。環境によっては正しく表示されません。"),
            suggestions,
        ));
    }
    out
}

fn rule_latin_spacing(src: &[char]) -> Vec<Lint> {
    let jp = |c: char| is_japanese(c) && !('\u{FF66}'..='\u{FF9F}').contains(&c);
    let latin = |c: char| c.is_ascii_alphanumeric();
    let (mut spaced, mut tight) = (Vec::new(), Vec::new());
    for i in 0..src.len() {
        let c = src[i];
        if c == ' ' && i > 0 && i + 1 < src.len() {
            let (a, b) = (src[i - 1], src[i + 1]);
            if jp(a) && latin(b) || latin(a) && jp(b) {
                spaced.push(i);
            }
        } else if let Some(&n) = src.get(i + 1)
            && (jp(c) && latin(n) || latin(c) && jp(n))
        {
            tight.push(i);
        }
    }
    if spaced.is_empty() || tight.is_empty() {
        return Vec::new();
    }
    // The minority style is flagged; on a tie, spaces are removed.
    if spaced.len() <= tight.len() {
        spaced
            .into_iter()
            .map(|i| {
                lint(
                    Span::new(i, i + 1),
                    LintKind::Formatting,
                    "和文と英数字の間のスペースの有無が混在しています（この文書ではスペースなしが多数）。",
                    vec![Suggestion::Remove],
                )
            })
            .collect()
    } else {
        tight
            .into_iter()
            .map(|i| {
                lint(
                    Span::new(i, i + 1),
                    LintKind::Formatting,
                    "和文と英数字の間のスペースの有無が混在しています（この文書ではスペースありが多数）。",
                    vec![Suggestion::InsertAfter(vec![' '])],
                )
            })
            .collect()
    }
}

fn is_japanese(c: char) -> bool {
    ('\u{3040}'..='\u{30FF}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{FF66}'..='\u{FF9F}').contains(&c)
        || c == '々'
}

fn rule_ascii_punct(src: &[char]) -> Vec<Lint> {
    let mut found: Vec<(usize, char)> = Vec::new();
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
        found.push((i, c));
    }
    // Some publications use "," as their comma throughout. That is a style, so commas are
    // only reported when they are the minority, or too few to be a deliberate choice.
    let ascii_commas = found.iter().filter(|f| f.1 == ',').count();
    let wide_commas = src.iter().filter(|c| **c == '、').count();
    let comma = ascii_commas <= wide_commas || ascii_commas < 3;
    found
        .into_iter()
        .filter(|&(_, c)| match c {
            ',' => comma,
            _ => true,
        })
        .map(|(i, c)| {
            let (to, name) = match c {
                ',' => ('、', "読点"),
                '.' => ('。', "句点"),
                '!' => ('！', "感嘆符"),
                _ => ('？', "疑問符"),
            };
            lint(
                Span::new(i, i + 1),
                LintKind::Punctuation,
                format!("日本語の文章では全角の{name}「{to}」を使用してください。"),
                vec![Suggestion::ReplaceWith(vec![to])],
            )
        })
        .collect()
}

const MAX_SENTENCE: usize = 100;
const MAX_TEN: usize = 3;

/// Sentences split on 。！？ and newlines, without surrounding whitespace.
fn sentences(src: &[char]) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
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

fn runs(src: &[char], pred: impl Fn(char) -> bool) -> Vec<Span> {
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

fn find_all(src: &[char], needle: &[char], reject_next: impl Fn(char) -> bool) -> Vec<Span> {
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
    phrases: Phrases,
    disabled: HashSet<&'static str>,
}

impl Linter {
    /// Loads the IPADIC dictionary built into the binary.
    pub fn new() -> Result<Self, String> {
        let dictionary = dictionary().map_err(|e| e.to_string())?;
        let segmenter = Segmenter::new(Mode::Normal, dictionary, None);
        Ok(Self {
            tokenizer: Tokenizer::new(segmenter),
            keigo: KeigoRules::new(),
            phrases: Phrases::new(),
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
    pub fn analyze<'a>(&self, text: &'a str) -> Result<Vec<Morph<'a>>, String> {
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
        let morphs = analyze(&self.tokenizer, text)?;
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
        if on("i_nuki") {
            out.extend(tag("i_nuki", rule_i_nuki(&morphs)));
        }
        if on("sa_ire") {
            out.extend(tag("sa_ire", rule_sa_ire(&morphs)));
        }
        if on("tari_tari") {
            out.extend(tag("tari_tari", rule_tari_tari(&morphs)));
        }
        if on("doubled_joshi") {
            out.extend(tag("doubled_joshi", rule_doubled_joshi(&morphs)));
        }
        if on("no_chain") {
            out.extend(tag("no_chain", rule_no_chain(&morphs)));
        }
        if on("doubled_conjunction") {
            out.extend(tag(
                "doubled_conjunction",
                rule_doubled_conjunction(&morphs),
            ));
        }
        if on("redundant") {
            out.extend(tag(
                "redundant",
                rule_redundant(text, &src, &morphs, &self.phrases),
            ));
        }
        if on("double_negative") {
            out.extend(tag(
                "double_negative",
                rule_double_negative(text, &self.phrases),
            ));
        }
        if on("kana_preferred") {
            out.extend(tag("kana_preferred", rule_kana_preferred(&morphs)));
        }
        if on("okurigana") {
            out.extend(tag("okurigana", rule_okurigana(&morphs)));
        }
        if on("bracket_pairs") {
            out.extend(tag("bracket_pairs", rule_bracket_pairs(&src)));
        }
        if on("platform_dependent") {
            out.extend(tag("platform_dependent", rule_platform_dependent(&src)));
        }
        if on("latin_spacing") {
            out.extend(tag("latin_spacing", rule_latin_spacing(&src)));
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

    fn rules(text: &str) -> Vec<&'static str> {
        let tagged = linter().lint_tagged(text).unwrap();
        tagged.into_iter().map(|(r, _)| r).collect()
    }

    #[test]
    fn every_rule_has_a_vietnamese_explanation() {
        for r in RULES {
            assert!(
                explain_vi(r.name).is_some(),
                "missing explanation: {}",
                r.name
            );
        }
    }

    #[test]
    fn findings_from_the_ud_japanese_treebank() {
        // The keigo stem must not swallow a preceding phrase.
        let l = lints("トロ刺身のお皿はお取りになられましたか。");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].span, Span::new(8, 18));
        // A document written with "," throughout is a style, not an error; a stray one is.
        assert_eq!(
            rules("5月11日,あいにくの雨でしたが,予定どおり開催し,多くの人が集まった。"),
            [] as [&str; 0]
        );
        assert_eq!(
            rules("今日は、晴れです。明日は,雨です、たぶん。"),
            ["ascii_punct"]
        );
    }

    #[test]
    fn colloquial_verb_forms() {
        assert_eq!(
            fixed("資料を作ってる。本を読んでます。"),
            "資料を作っている。本を読んでいます。"
        );
        assert_eq!(
            fixed("資料を読まさせていただきました。"),
            "資料を読ませていただきました。"
        );
        // 一段動詞 + させる and plain 「育てる」 are correct.
        assert_eq!(rules("子供に食べさせる。花を育てる。"), [] as [&str; 0]);
    }

    #[test]
    fn sentence_structure_rules() {
        assert_eq!(rules("休日は映画を見たり本を読みます。"), ["tari_tari"]);
        // A single たり closed by する is an accepted way to give one example.
        assert_eq!(
            rules("後で分かったりする。音楽をかけたりもする。混乱させたりしないこと。"),
            [] as [&str; 0]
        );
        assert_eq!(rules("映画を見たり、本を読んだりします。"), [] as [&str; 0]);
        assert_eq!(rules("東京で駅で会った。"), ["doubled_joshi"]);
        assert_eq!(
            rules("これは本ではない。東京で、駅前で会った。肉も魚も食べる。"),
            [] as [&str; 0]
        );
        assert_eq!(rules("田中さんの部署の課長の机だ。"), ["no_chain"]);
        assert_eq!(
            rules("しかし、雨が降った。しかし、試合は続いた。"),
            ["doubled_conjunction"]
        );
        assert_eq!(rules("それは分からなくはない。"), ["double_negative"]);
    }

    #[test]
    fn redundant_expressions() {
        assert_eq!(
            fixed("設定を変更することができます。まず最初に確認を行います。第3回目です。"),
            "設定を変更できます。最初に確認します。第3回です。"
        );
        // A modified noun needs more than a mechanical rewrite, so it is left alone.
        assert_eq!(rules("詳細な調査を行った。"), [] as [&str; 0]);
    }

    #[test]
    fn kana_and_okurigana() {
        assert_eq!(
            fixed(
                "確認する事が大切です。ご覧下さい。教えて頂きました。出来ると思います。宜しくお願い致します。"
            ),
            "確認することが大切です。ご覧ください。教えていただきました。できると思います。よろしくお願いいたします。"
        );
        assert_eq!(
            rules("その時、彼は来た。静かな所だ。出来事を話す。"),
            [] as [&str; 0]
        );
        assert_eq!(fixed("大事な事だ。"), "大事なことだ。");
        assert_eq!(
            fixed("会議を行なう。気持ちを表わす。"),
            "会議を行う。気持ちを表す。"
        );
        assert_eq!(
            rules("銀行に行く。行う予定だ。学習塾、銀行など多様な店舗がある。"),
            [] as [&str; 0]
        );
    }

    #[test]
    fn brackets_and_characters() {
        assert_eq!(rules("「こんにちは、と言った。"), ["bracket_pairs"]);
        assert_eq!(
            rules("「彼は『はい』と言った」。手順は1）開く、2）閉じる。"),
            [] as [&str; 0]
        );
        assert_eq!(
            fixed("㈱山田の長さ5㎝のⅢ型。"),
            "(株)山田の長さ5cmのIII型。"
        );
        assert_eq!(
            fixed("このAPIはJSON を返す。HTTPとTCPを使う。"),
            "このAPIはJSONを返す。HTTPとTCPを使う。"
        );
        assert_eq!(rules("この API は JSON を返す。"), [] as [&str; 0]);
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
        assert_eq!(Linter::rules().len(), 23);
    }
}
