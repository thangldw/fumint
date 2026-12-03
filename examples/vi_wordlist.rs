//! Lints every entry of a one-word-per-line list (e.g. hunspell-vi `.dic`) in isolation and
//! prints the ones that get flagged. Used to measure false positives of syllable-level rules.
use fumint::vi::Linter;

fn main() {
    let path = std::env::args().nth(1).expect("usage: vi_wordlist FILE");
    let text = std::fs::read_to_string(path).expect("read");
    let linter = Linter::new()
        .disable("tone_style")
        .disable("sentence_capitalization");
    let (mut total, mut flagged) = (0, 0);
    for w in text
        .lines()
        .skip(1)
        .map(|l| l.split('/').next().unwrap_or("").trim())
    {
        if w.is_empty() {
            continue;
        }
        total += 1;
        let lints = linter.lint(w);
        if !lints.is_empty() {
            flagged += 1;
            println!("{w}\t{}", lints[0].message);
        }
    }
    eprintln!("{flagged}/{total} flagged");
}
