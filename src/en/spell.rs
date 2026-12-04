//! Corrections for a word that is not in the lexicon.

use super::lexicon::{Entry, Lexicon, MASS, NOUN, PLURAL, VARIANT, VERB};

/// Words commonly run together, and what they should be.
const RUN_TOGETHER: &[(&str, &str)] = &[
    ("alot", "a lot"),
    ("aswell", "as well"),
    ("atleast", "at least"),
    ("eachother", "each other"),
    ("everytime", "every time"),
    ("incase", "in case"),
    ("infact", "in fact"),
    ("infront", "in front"),
    ("inorder", "in order"),
    ("noone", "no one"),
    ("ofcourse", "of course"),
    ("thankyou", "thank you"),
    ("alright", "all right"),
    ("allready", "already"),
    ("untill", "until"),
    ("donot", "do not"),
    ("donnot", "do not"),
    ("cannnot", "cannot"),
    ("wanna", "want to"),
    ("gonna", "going to"),
    ("gotta", "got to"),
    ("u", "you"),
    ("ur", "your"),
    ("thier", "their"),
    ("becuase", "because"),
    ("becouse", "because"),
    ("beacuse", "because"),
    ("wich", "which"),
    ("whith", "with"),
    ("coz", "because"),
    ("cuz", "because"),
    ("thru", "through"),
    ("tho", "though"),
    ("pls", "please"),
    ("plz", "please"),
    ("thx", "thanks"),
];

/// Optimal string alignment distance (insert, delete, substitute, swap neighbours), or
/// `None` when it is above `max`.
pub fn distance(a: &[u8], b: &[u8], max: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let w = b.len() + 1;
    let mut rows = [vec![0usize; w], vec![0usize; w], vec![0usize; w]];
    for (j, c) in rows[1].iter_mut().enumerate() {
        *c = j;
    }
    for i in 1..=a.len() {
        let (before, rest) = rows.split_at_mut(1);
        let (prev, cur) = rest.split_at_mut(1);
        let (before, prev, cur) = (&before[0], &prev[0], &mut cur[0]);
        cur[0] = i;
        let mut best = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(before[j - 2] + 1);
            }
            cur[j] = d;
            best = best.min(d);
        }
        if best > max {
            return None;
        }
        rows.rotate_left(1);
    }
    let d = rows[1][b.len()];
    (d <= max).then_some(d)
}

/// A rough key of how the word sounds: its consonants, with look-alikes merged.
fn sound(word: &str) -> Vec<u8> {
    let w = word.to_ascii_lowercase();
    let w = w
        .replace("ph", "f")
        .replace("gh", "")
        .replace("ck", "k")
        .replace("wr", "r")
        .replace("wh", "w")
        .replace("tio", "sho")
        .replace("sio", "sho")
        .replace("cio", "sho");
    let b = w.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    for (i, &c) in b.iter().enumerate() {
        let c = match c {
            b'c' if matches!(b.get(i + 1), Some(b'e' | b'i' | b'y')) => b's',
            b'c' | b'q' => b'k',
            b'z' => b's',
            b'x' => b'k',
            b'j' => b'g',
            b'v' => b'f',
            b'd' => b't',
            b'b' => b'p',
            b'm' => b'n',
            b'a' | b'e' | b'i' | b'o' | b'u' | b'y' | b'h' | b'w' | b'\'' | b'-' => {
                if i == 0 {
                    b'a'
                } else {
                    continue;
                }
            }
            c => c,
        };
        if out.last() != Some(&c) {
            out.push(c);
        }
    }
    out
}

/// The word with runs of a repeated letter shortened to one.
fn undoubled(word: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(word.len());
    for &c in word {
        if out.last() != Some(&c) {
            out.push(c);
        }
    }
    out
}

pub struct Candidate {
    pub word: String,
    pub distance: usize,
    pub rank: u8,
    /// Sounds like the misspelled word.
    pub alike: bool,
    score: i32,
}

impl Candidate {
    /// From a table of known slips, not from a search for near words.
    pub fn certain(&self) -> bool {
        self.score <= -180
    }
}

/// What an over-regular form ("choosed", "childs", "informations") should have been.
fn regularized(lex: &Lexicon, lower: &str) -> Option<String> {
    for suffix in ["ed", "d"] {
        if let Some(stem) = lower.strip_suffix(suffix)
            && let Some((past, _)) = lex.irregular(stem)
        {
            return Some(past.to_string());
        }
    }
    for suffix in ["es", "s"] {
        if let Some(stem) = lower.strip_suffix(suffix)
            && let Some(e) = lex.get(stem)
        {
            if e.is(MASS) && e.is(NOUN) && !e.is(VERB) {
                return Some(stem.to_string());
            }
            if e.is(NOUN)
                && let Some(p) = lex.plural(stem)
                && p != lower
            {
                return Some(p);
            }
            // "childrens", "peoples".
            if e.is(PLURAL) && !e.is(NOUN) {
                return Some(stem.to_string());
            }
        }
    }
    None
}

/// Two known words that `lower` could be with the space put back.
fn split(lex: &Lexicon, lower: &str) -> Option<String> {
    if !lower.is_ascii() || lower.len() < 5 {
        return None;
    }
    let mut best: Option<(u8, String)> = None;
    for at in 2..=lower.len() - 2 {
        let (a, b) = lower.split_at(at);
        let (Some(ea), Some(eb)) = (lex.get(a), lex.get(b)) else {
            continue;
        };
        let rank = ea.rank.max(eb.rank);
        if rank <= 5 && best.as_ref().is_none_or(|x| rank < x.0) {
            best = Some((rank, format!("{a} {b}")));
        }
    }
    best.map(|b| b.1)
}

/// Candidates for the unknown word `lower`, best first, among the words of `regions`.
/// `capital`: the word was written with a capital letter.
pub fn candidates(lex: &Lexicon, lower: &str, regions: u8, capital: bool) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    let fixed = |word: &str, score: i32| Candidate {
        word: word.to_string(),
        distance: 1,
        rank: 0,
        alike: true,
        score,
    };
    if let Some((_, to)) = RUN_TOGETHER.iter().find(|(from, _)| *from == lower) {
        out.push(fixed(to, -200));
    }
    if let Some(to) = regularized(lex, lower) {
        out.push(fixed(&to, -180));
    }
    if !lower.is_ascii() {
        return out;
    }
    let word = lower.as_bytes();
    let n = word.len();
    let max = match n {
        0..=4 => 1,
        5..=8 => 2,
        _ => 3,
    };
    let key = sound(lower);
    let flat = undoubled(word);
    let lines = (n.saturating_sub(max)..=n + max).flat_map(|len| lex.of_len(len));
    let mask = super::lexicon::letters(lower);
    for &i in lines {
        // An edit changes at most two letters of the set.
        if (lex.letters_at(i as usize) ^ mask).count_ones() as usize > 2 * max {
            continue;
        }
        let cand = lex.word(i as usize);
        if !cand.is_ascii() {
            continue;
        }
        let name = cand.as_bytes()[0].is_ascii_uppercase();
        let folded;
        let c: &[u8] = if name {
            folded = cand.to_ascii_lowercase();
            folded.as_bytes()
        } else {
            cand.as_bytes()
        };
        // Two edits only for words that begin alike: the first letter is rarely wrong.
        let limit = if c[0] == word[0] { max } else { 1 };
        let Some(d) = distance(word, c, limit) else {
            continue;
        };
        let entry: Entry = lex.at(i as usize).1;
        if d == 0 && !name || entry.is(VARIANT) || entry.regions & regions == 0 {
            continue;
        }
        // Three edits only where the words still sound alike.
        if d == 3 && sound(cand) != key {
            continue;
        }
        let alike = sound(cand) == key;
        let mut score = 20 * d as i32 + 3 * i32::from(entry.rank);
        if name {
            // A case-only difference ("french") is certainly the name; otherwise a name is
            // a likely correction only of a word that was written with a capital.
            score += match (d, capital) {
                (0, _) => -100,
                (_, true) => 0,
                (_, false) => 18,
            };
        }
        if c[0] != word[0] {
            score += 8;
        }
        // The commonest slips: two letters swapped, a letter doubled or undoubled, a letter
        // dropped; then anything that still sounds the same.
        let mut sorted = (word.to_vec(), c.to_vec());
        sorted.0.sort_unstable();
        sorted.1.sort_unstable();
        if sorted.0 == sorted.1 && d == 1 {
            score -= 10;
        } else if undoubled(c) == flat {
            score -= 8;
        } else if c.len() == n + 1 && d == 1 {
            score -= 4;
        } else if c.len() == n
            && d == 1
            && word
                .iter()
                .zip(c)
                .all(|(a, b)| a == b || b"aeiouy".contains(a) && b"aeiouy".contains(b))
        {
            // One vowel for another.
            score -= 4;
        }
        if alike {
            score -= 6;
        }
        // A short word is one slip away from many others.
        if n <= 3 && entry.rank > 3 {
            score += 12;
        }
        out.push(Candidate {
            word: cand.to_string(),
            distance: d,
            rank: entry.rank,
            alike,
            score,
        });
    }
    if let Some(two) = split(lex, lower) {
        let near = out.iter().any(|c| c.distance == 1 && c.rank <= 5);
        out.push(Candidate {
            word: two,
            distance: 1,
            rank: 5,
            alike: false,
            score: if near { 34 } else { 16 },
        });
    }
    out.sort_by(|a, b| a.score.cmp(&b.score).then_with(|| a.word.cmp(&b.word)));
    out.dedup_by(|a, b| a.word == b.word);
    out.truncate(5);
    out
}

#[cfg(test)]
mod tests {
    use super::super::lexicon::{ALL_REGIONS, lexicon};
    use super::*;

    fn first(word: &str) -> String {
        candidates(lexicon(), word, ALL_REGIONS, false)
            .first()
            .map(|c| c.word.clone())
            .unwrap_or_default()
    }

    #[test]
    fn measures_edits() {
        assert_eq!(distance(b"sistem", b"system", 2), Some(1));
        assert_eq!(distance(b"teh", b"the", 2), Some(1));
        assert_eq!(distance(b"abc", b"xyz", 2), None);
        assert_eq!(sound("fone"), sound("phone"));
    }

    #[test]
    fn ranks_the_likely_word_first() {
        for (wrong, right) in [
            ("sistem", "system"),
            ("tomorow", "tomorrow"),
            ("recieve", "receive"),
            ("developped", "developed"),
            ("tecnology", "technology"),
            ("becouse", "because"),
            ("alot", "a lot"),
            ("choosed", "chose"),
            ("childs", "children"),
            ("informations", "information"),
            ("english", "English"),
            ("wich", "which"),
            ("goverment", "government"),
        ] {
            assert_eq!(first(wrong), right, "{wrong}");
        }
    }
}
