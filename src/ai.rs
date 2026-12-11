//! Optional pass by a language model running on this machine.
//!
//! Rules cannot judge everything: a real word used in the wrong place (`sữa chữa`), a wrong
//! kanji from kana-kanji conversion (`以外と`), a missing diacritic. This module asks a local
//! model for a corrected copy of each line and turns the differences into findings, and can
//! rewrite text in another register.
//!
//! It speaks the OpenAI-compatible chat API that Ollama, llama.cpp's `llama-server` and
//! LM Studio all serve on localhost. Nothing leaves the machine: endpoints other than the
//! loopback interface are refused unless explicitly allowed.

use std::time::Duration;

use crate::doc::{self, Format};
use crate::{Lang, Lint, LintKind, Span, Suggestion, lint};

/// Name of the rule the model's findings are reported under.
pub const RULE: &str = "ai";
/// Ollama's default address.
pub const DEFAULT_ENDPOINT: &str = "http://127.0.0.1:11434/v1";
/// Longer lines are skipped: the diff is quadratic and small models drift on long input.
const MAX_LINE: usize = 1200;

/// A chat endpoint and the model to ask.
#[derive(Debug, Clone)]
pub struct Client {
    endpoint: String,
    model: String,
    timeout: Duration,
}

fn is_loopback(endpoint: &str) -> bool {
    let Some(rest) = endpoint.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    host == "localhost" || host == "::1" || host.starts_with("127.")
}

impl Client {
    /// `endpoint` is the base URL ending in `/v1`. Unless `allow_remote`, it must be on the
    /// loopback interface.
    pub fn new(endpoint: &str, model: &str, allow_remote: bool) -> Result<Self, String> {
        if !endpoint.starts_with("http://") {
            return Err(format!(
                "AI endpoint must start with http:// (got {endpoint})"
            ));
        }
        if !allow_remote && !is_loopback(endpoint) {
            return Err(format!(
                "AI endpoint {endpoint} is not on this machine; set `remote = true` under [ai] to allow it"
            ));
        }
        if model.is_empty() {
            return Err(
                "no AI model set: use --ai-model=NAME or `model` under [ai] (for example qwen2.5:7b)"
                    .into(),
            );
        }
        Ok(Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            model: model.to_string(),
            timeout: Duration::from_secs(120),
        })
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// One system + user exchange; returns the reply text.
    pub fn chat(&self, system: &str, user: &str) -> Result<String, String> {
        let body = serde_json::json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
            "temperature": 0,
            "stream": false,
        });
        let url = format!("{}/chat/completions", self.endpoint);
        let mut response = ureq::post(&url)
            .config()
            .timeout_global(Some(self.timeout))
            // Read error bodies below; and, as before, ignore HTTP(S)_PROXY for a local server.
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(|e| format!("{url}: {e} (is the local model server running?)"))?;
        let status = response.status();
        let reply = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("{url}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{url}: HTTP {}: {}", status.as_u16(), reply.trim()));
        }
        let v: serde_json::Value =
            serde_json::from_str(&reply).map_err(|e| format!("{url}: bad JSON: {e}"))?;
        v.pointer("/choices/0/message/content")
            .and_then(|c| c.as_str())
            .map(clean)
            .ok_or_else(|| format!("{url}: reply has no choices[0].message.content"))
    }
}

/// Drop what chat models wrap around the answer: reasoning blocks, code fences, quotes.
fn clean(reply: &str) -> String {
    let mut s = reply.to_string();
    while let (Some(a), Some(b)) = (s.find("<think>"), s.find("</think>")) {
        if a > b {
            break;
        }
        s.replace_range(a..b + "</think>".len(), "");
    }
    let mut s = s.trim();
    if let Some(inner) = s.strip_prefix("```").and_then(|r| r.strip_suffix("```")) {
        s = inner
            .split_once('\n')
            .map_or(inner, |(_, body)| body)
            .trim();
    }
    s.to_string()
}

/// How [`rewrite`] should change the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// 敬体・敬語 / lịch sự, trang trọng với người nhận.
    Polite,
    /// 常体 (だ・である) / trung tính, không kính ngữ.
    Plain,
    /// Formal written register.
    Formal,
    /// Shorter, same content.
    Concise,
    /// Vietnamese typed without diacritics -> with diacritics.
    Diacritics,
}

impl Style {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "polite" | "keigo" => Some(Style::Polite),
            "plain" => Some(Style::Plain),
            "formal" => Some(Style::Formal),
            "concise" => Some(Style::Concise),
            "diacritics" => Some(Style::Diacritics),
            _ => None,
        }
    }
}

const ONLY: &str = "Keep names, numbers, technical terms and line structure exactly. \
Output only the resulting text: no explanation, no quotation marks, no notes.";

fn proofread_prompt(lang: Lang) -> String {
    let what = match lang {
        Lang::Vi => {
            "You are a careful Vietnamese proofreader. Fix only clear mistakes: misspelled \
             words, wrong or missing diacritics, and a wrong word chosen among words that sound \
             alike (for example \"sữa chữa\" must be \"sửa chữa\")."
        }
        Lang::Ja => {
            "You are a careful Japanese proofreader. Fix only clear mistakes: 誤字・脱字, a \
             wrong kanji chosen by kana-kanji conversion (同音異義語, for example 「以外と」 must \
             be 「意外と」), and a clearly wrong particle (助詞)."
        }
        Lang::En => {
            "You are a careful English proofreader. Fix only clear mistakes: misspelled words, \
             a wrong word chosen among words that sound alike (for example \"their\" for \
             \"there\"), and clear grammatical errors such as subject-verb agreement."
        }
    };
    format!(
        "{what} Do not rephrase, do not change style, word order or punctuation, and do not \
         add or remove information. If nothing is wrong, return the text unchanged. {ONLY}"
    )
}

fn rewrite_prompt(lang: Lang, style: Style) -> String {
    let what = match (lang, style) {
        (Lang::Ja, Style::Polite) => {
            "Rewrite the Japanese text in polite business style (です・ます体 with appropriate \
             敬語 toward the reader). Do not use 二重敬語."
        }
        (Lang::Ja, Style::Plain) => "Rewrite the Japanese text in plain style (常体: だ・である).",
        (Lang::Ja, Style::Formal) => {
            "Rewrite the Japanese text in a formal written register suitable for an official \
             document, without colloquial forms (ら抜き, い抜き)."
        }
        (Lang::Ja, Style::Concise) => {
            "Rewrite the Japanese text more concisely, keeping every fact and the same register."
        }
        (Lang::Vi, Style::Polite) => {
            "Rewrite the Vietnamese text in a polite, respectful tone suitable for a customer \
             or a superior, keeping the same pronouns of address where they are given."
        }
        (Lang::Vi, Style::Plain) => {
            "Rewrite the Vietnamese text in a neutral, plain tone without honorific padding."
        }
        (Lang::Vi, Style::Formal) => {
            "Rewrite the Vietnamese text in a formal written register suitable for an official \
             document, without chat abbreviations or slang."
        }
        (Lang::Vi, Style::Concise) => {
            "Rewrite the Vietnamese text more concisely, keeping every fact and the same tone."
        }
        (Lang::Vi, Style::Diacritics) => {
            "The Vietnamese text was typed without diacritics. Restore the diacritics. Do not \
             change, add or remove any word."
        }
        (Lang::En, Style::Polite) => {
            "Rewrite the English text in a polite, courteous tone suitable for a customer or a \
             superior."
        }
        (Lang::En, Style::Plain) => {
            "Rewrite the English text in plain language: short sentences, common words, active \
             voice."
        }
        (Lang::En, Style::Formal) => {
            "Rewrite the English text in a formal written register suitable for an official \
             document, without contractions or slang."
        }
        (Lang::En, Style::Concise) => {
            "Rewrite the English text more concisely, keeping every fact and the same tone."
        }
        (Lang::Ja | Lang::En, Style::Diacritics) => "Return the text unchanged.",
    };
    format!("{what} Do not add or remove information. {ONLY}")
}

/// A corrected copy of `text` (one line or sentence).
pub fn proofread(client: &Client, text: &str, lang: Lang) -> Result<String, String> {
    client.chat(&proofread_prompt(lang), text)
}

/// `text` rewritten in `style`.
pub fn rewrite(client: &Client, text: &str, lang: Lang, style: Style) -> Result<String, String> {
    client.chat(&rewrite_prompt(lang, style), text)
}

/// A replacement of `a[start..end]` by `with`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub with: Vec<char>,
}

fn latin_word(c: char) -> bool {
    c.is_alphanumeric()
        && !('\u{2E80}'..='\u{9FFF}').contains(&c)
        && !('\u{FF00}'..='\u{FFEF}').contains(&c)
}

/// Differences between `a` and `b` as edits on `a`. Edits in Latin-script text grow to whole
/// words, so a suggestion replaces `sữa` by `sửa` rather than `ữ` by `ử`; an insertion takes
/// a neighbouring character so that every edit covers some text.
pub fn diff(a: &[char], b: &[char]) -> Vec<Edit> {
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    let (n, m) = (am.len(), bm.len());
    // Longest common subsequence lengths of the suffixes am[i..], bm[j..].
    let mut lcs = vec![0u32; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i * (m + 1) + j] = if am[i] == bm[j] {
                lcs[(i + 1) * (m + 1) + j + 1] + 1
            } else {
                lcs[(i + 1) * (m + 1) + j].max(lcs[i * (m + 1) + j + 1])
            };
        }
    }
    // (a_start, a_end, b_start, b_end), in order, never touching.
    let mut hunks: Vec<(usize, usize, usize, usize)> = Vec::new();
    let (mut i, mut j) = (0, 0);
    let mut open: Option<(usize, usize)> = None;
    while i < n || j < m {
        if i < n && j < m && am[i] == bm[j] {
            if let Some((ai, bj)) = open.take() {
                hunks.push((pre + ai, pre + i, pre + bj, pre + j));
            }
            i += 1;
            j += 1;
            continue;
        }
        open.get_or_insert((i, j));
        if j == m || (i < n && lcs[(i + 1) * (m + 1) + j] >= lcs[i * (m + 1) + j + 1]) {
            i += 1;
        } else {
            j += 1;
        }
    }
    if let Some((ai, bj)) = open {
        hunks.push((pre + ai, pre + n, pre + bj, pre + m));
    }

    let mut out: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (mut s, mut e, mut bs, mut be) in hunks {
        // Outside a hunk the two texts are aligned one to one, so both sides grow together.
        let floor = out.last().map_or(0, |h| h.1);
        let touches_word = |s: usize, e: usize, bs: usize, be: usize| {
            a[s..e].iter().chain(&b[bs..be]).any(|&c| latin_word(c))
                || (s > 0 && e < a.len() && latin_word(a[s - 1]) && latin_word(a[e]))
        };
        if touches_word(s, e, bs, be) {
            while s > floor && latin_word(a[s - 1]) {
                s -= 1;
                bs -= 1;
            }
            while e < a.len() && be < b.len() && latin_word(a[e]) && a[e] == b[be] {
                e += 1;
                be += 1;
            }
        }
        if s == e {
            if s > floor {
                s -= 1;
                bs -= 1;
            } else if e < a.len() && be < b.len() && a[e] == b[be] {
                e += 1;
                be += 1;
            }
        }
        match out.last_mut() {
            Some(prev) if prev.1 >= s => {
                prev.1 = e;
                prev.3 = be;
            }
            _ => out.push((s, e, bs, be)),
        }
    }
    out.into_iter()
        .filter(|h| h.0 < h.1)
        .map(|(s, e, bs, be)| Edit {
            start: s,
            end: e,
            with: b[bs..be].to_vec(),
        })
        .collect()
}

/// Whether `revised` is still the same line with corrections, not something else.
fn plausible(original: &[char], revised: &[char], edits: &[Edit]) -> bool {
    if revised.contains(&'\n') || revised.is_empty() {
        return false;
    }
    let (n, m) = (original.len() as f32, revised.len() as f32);
    let changed: usize = edits.iter().map(|e| e.end - e.start).sum();
    (0.7..=1.4).contains(&(m / n)) && (changed as f32) <= n * 0.4
}

/// Lines worth sending to the model: `(start, end, language)` with trailing space trimmed.
fn prose_lines(
    src: &[char],
    format: Format,
    lang: Option<Lang>,
) -> Vec<(usize, usize, Lang, bool)> {
    let mask = doc::mask(src, format);
    doc::units(src, &mask, format)
        .into_iter()
        .filter_map(|(s, e, detected)| {
            let l = lang.or(detected)?;
            let mut e = e.min(src.len());
            while e > s && src[e - 1].is_whitespace() {
                e -= 1;
            }
            let mut s = s;
            while s < e && src[s].is_whitespace() {
                s += 1;
            }
            let prose = (s..e)
                .filter(|&i| !mask[i] && src[i].is_alphabetic())
                .count();
            let masked = (s..e).any(|i| mask[i]);
            (prose >= 4 && e - s <= MAX_LINE).then_some((s, e, l, masked))
        })
        .collect()
}

/// Ask the model to proofread every prose line of `text`; the differences come back as lints
/// for [`crate::Checker::check_with`]. A line whose answer is not a light correction of the
/// line is ignored.
pub fn findings(
    client: &Client,
    text: &str,
    lang: Option<Lang>,
    format: Format,
) -> Result<Vec<(&'static str, Lang, Lint)>, String> {
    let src: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    for (s, e, l, _) in prose_lines(&src, format, lang) {
        let original = &src[s..e];
        let line: String = original.iter().collect();
        let revised: Vec<char> = proofread(client, &line, l)?.chars().collect();
        let edits = diff(original, &revised);
        if !plausible(original, &revised, &edits) {
            continue;
        }
        for edit in edits {
            let from: String = original[edit.start..edit.end].iter().collect();
            let to: String = edit.with.iter().collect();
            let (message, suggestion) = match (l, edit.with.is_empty()) {
                (Lang::Vi, false) => (
                    format!("Gợi ý của mô hình: \"{from}\" → \"{to}\"."),
                    Suggestion::ReplaceWith(edit.with),
                ),
                (Lang::Vi, true) => (
                    format!("Gợi ý của mô hình: bỏ \"{from}\"."),
                    Suggestion::Remove,
                ),
                (Lang::Ja, false) => (
                    format!("モデルの提案:「{from}」→「{to}」"),
                    Suggestion::ReplaceWith(edit.with),
                ),
                (Lang::Ja, true) => (format!("モデルの提案:「{from}」を削除"), Suggestion::Remove),
                (Lang::En, false) => (
                    format!("Suggested by the model: “{from}” → “{to}”."),
                    Suggestion::ReplaceWith(edit.with),
                ),
                (Lang::En, true) => (
                    format!("Suggested by the model: remove “{from}”."),
                    Suggestion::Remove,
                ),
            };
            out.push((
                RULE,
                l,
                lint(
                    Span::new(s + edit.start, s + edit.end),
                    LintKind::Miscellaneous,
                    message,
                    vec![suggestion],
                ),
            ));
        }
    }
    Ok(out)
}

fn cjk(c: char) -> bool {
    ('\u{2E80}'..='\u{9FFF}').contains(&c)
}

/// Letters without Vietnamese diacritics, lower-cased.
fn bare(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    text.nfd()
        .filter(|c| !('\u{0300}'..='\u{036F}').contains(c))
        .map(|c| if c == 'đ' || c == 'Đ' { 'd' } else { c })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether a rewritten line can replace the original. Small models sometimes answer in
/// another script or change words while "restoring diacritics".
fn acceptable(original: &str, revised: &str, lang: Lang, style: Style) -> bool {
    if revised.is_empty() || revised.contains('\n') {
        return false;
    }
    if lang == Lang::Vi && revised.chars().any(cjk) && !original.chars().any(cjk) {
        return false;
    }
    style != Style::Diacritics || bare(original) == bare(revised)
}

/// `text` with every prose line rewritten in `style`. Lines that contain markup or code are
/// left as they are, and so is a line whose answer fails [`acceptable`].
pub fn rewrite_document(
    client: &Client,
    text: &str,
    lang: Option<Lang>,
    format: Format,
    style: Style,
) -> Result<String, String> {
    let src: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    for (s, e, l, masked) in prose_lines(&src, format, lang) {
        if masked || (style == Style::Diacritics && l != Lang::Vi) {
            continue;
        }
        let line: String = src[s..e].iter().collect();
        let revised = rewrite(client, &line, l, style)?;
        if !acceptable(&line, &revised, l, style) {
            continue;
        }
        out.extend(&src[at..s]);
        out.push_str(&revised);
        at = e;
    }
    out.extend(&src[at..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edits(a: &str, b: &str) -> Vec<(String, String)> {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        diff(&a, &b)
            .into_iter()
            .map(|e| (a[e.start..e.end].iter().collect(), e.with.iter().collect()))
            .collect()
    }

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn diff_grows_to_words_and_covers_text() {
        assert_eq!(
            edits("Tôi sữa chữa máy tinh.", "Tôi sửa chữa máy tính."),
            pairs(&[("sữa", "sửa"), ("tinh", "tính")])
        );
        // An inserted or removed word takes a neighbour so the edit has a span.
        assert_eq!(
            edits("Tôi đi rồi.", "Tôi đã đi rồi."),
            pairs(&[("đi", "đã đi")])
        );
        assert_eq!(
            edits("Tôi đã đã đi.", "Tôi đã đi."),
            pairs(&[("đã đi", "đi")])
        );
        // Japanese stays at character level.
        assert_eq!(
            edits("以外と簡単だ。", "意外と簡単だ。"),
            pairs(&[("以", "意")])
        );
        assert_eq!(
            edits("資料を見れます。", "資料を見られます。"),
            pairs(&[("見", "見ら")])
        );
        assert!(edits("Không đổi.", "Không đổi.").is_empty());
    }

    #[test]
    fn rejects_answers_that_are_not_corrections() {
        let check = |a: &str, b: &str| {
            let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
            plausible(&a, &b, &diff(&a, &b))
        };
        assert!(check("Tôi sữa chữa máy tính.", "Tôi sửa chữa máy tính."));
        assert!(!check(
            "Tôi sữa chữa máy tính.",
            "Here is the corrected text: Tôi sửa chữa máy tính."
        ));
        assert!(!check("Tôi sữa chữa máy tính.", "Dòng một\nDòng hai"));
    }

    #[test]
    fn rewrites_are_checked_before_use() {
        use Style::{Diacritics, Formal};
        assert!(acceptable(
            "Toi di lam.",
            "Tôi đi làm.",
            Lang::Vi,
            Diacritics
        ));
        assert!(!acceptable(
            "Toi di lam.",
            "Tôi đã đi làm.",
            Lang::Vi,
            Diacritics
        ));
        assert!(!acceptable(
            "Em gửi rồi nha.",
            "Tôi đã gửi, xin恳请anh xem.",
            Lang::Vi,
            Formal
        ));
        assert!(acceptable(
            "Em gửi rồi nha.",
            "Tôi đã gửi rồi ạ.",
            Lang::Vi,
            Formal
        ));
        assert!(!acceptable("見た。", "", Lang::Ja, Formal));
    }

    #[test]
    fn only_local_endpoints_by_default() {
        assert!(Client::new("http://127.0.0.1:11434/v1", "m", false).is_ok());
        assert!(Client::new("http://localhost:8080/v1", "m", false).is_ok());
        assert!(Client::new("http://[::1]:8080/v1", "m", false).is_ok());
        assert!(Client::new("http://192.168.1.5:11434/v1", "m", false).is_err());
        assert!(Client::new("http://localhost.example.com/v1", "m", false).is_err());
        assert!(Client::new("http://192.168.1.5:11434/v1", "m", true).is_ok());
        assert!(Client::new("https://api.example.com/v1", "m", true).is_err());
        assert!(Client::new("http://127.0.0.1:11434/v1", "", false).is_err());
        assert_eq!(clean("<think>hmm</think>\n```\nXin chào\n```"), "Xin chào");
    }
}
