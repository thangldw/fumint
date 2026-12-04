//! Document layer: which characters are prose (as opposed to markup, code or URLs), which
//! language each paragraph is written in, and inline `fumint-disable` directives.

use crate::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Plain,
    Markdown,
    Html,
    Latex,
    /// Source code: only comments are prose.
    Code(Comments),
}

/// Comment syntax of a programming language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comments {
    /// Line comment marker, e.g. `//`, `#` or `--`.
    line: Option<&'static str>,
    /// Block comment delimiters, e.g. `/*` and `*/`.
    block: Option<(&'static str, &'static str)>,
    /// Whether `'…'` is a string (JavaScript, Python) rather than a char or lifetime (Rust, C).
    single_quote_strings: bool,
}

impl Comments {
    pub const C_LIKE: Self = Self {
        line: Some("//"),
        block: Some(("/*", "*/")),
        single_quote_strings: false,
    };
    pub const SCRIPT: Self = Self {
        line: Some("//"),
        block: Some(("/*", "*/")),
        single_quote_strings: true,
    };
    pub const HASH: Self = Self {
        line: Some("#"),
        block: None,
        single_quote_strings: true,
    };
    pub const DASH: Self = Self {
        line: Some("--"),
        block: Some(("/*", "*/")),
        single_quote_strings: true,
    };
    pub const CSS: Self = Self {
        line: None,
        block: Some(("/*", "*/")),
        single_quote_strings: true,
    };
}

impl Format {
    /// Format by file extension: Markdown, HTML, LaTeX or a programming language; plain text
    /// otherwise.
    pub fn from_path(path: &str) -> Self {
        let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "md" | "markdown" | "mdx" => Format::Markdown,
            "html" | "htm" | "xhtml" => Format::Html,
            "tex" | "latex" | "sty" => Format::Latex,
            "rs" | "c" | "h" | "cc" | "cpp" | "hpp" | "java" | "go" | "kt" | "kts" | "swift"
            | "cs" | "scala" => Format::Code(Comments::C_LIKE),
            "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "php" | "dart" => {
                Format::Code(Comments::SCRIPT)
            }
            "py" | "rb" | "sh" | "bash" | "zsh" | "yaml" | "yml" | "toml" | "pl" | "r" | "ps1" => {
                Format::Code(Comments::HASH)
            }
            "sql" | "lua" | "hs" => Format::Code(Comments::DASH),
            "css" | "scss" => Format::Code(Comments::CSS),
            _ => Format::Plain,
        }
    }
}

/// `(start, end)` of every line, without the trailing newline.
pub fn lines(src: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &c) in src.iter().enumerate() {
        if c == '\n' {
            out.push((start, i));
            start = i + 1;
        }
    }
    out.push((start, src.len()));
    out
}

fn starts_with(src: &[char], at: usize, pat: &str) -> bool {
    (at..).zip(pat.chars()).all(|(i, p)| src.get(i) == Some(&p))
}

fn find(src: &[char], from: usize, to: usize, pat: &str) -> Option<usize> {
    (from..to).find(|&i| starts_with(src, i, pat))
}

fn fill(mask: &mut [bool], from: usize, to: usize) {
    for m in &mut mask[from..to] {
        *m = true;
    }
}

fn mask_urls(src: &[char], mask: &mut [bool], start: usize, end: usize) {
    let mut i = start;
    while i < end {
        if starts_with(src, i, "http://") || starts_with(src, i, "https://") {
            let mut j = i;
            while j < end
                && src[j].is_ascii()
                && !src[j].is_whitespace()
                && !"<>\"".contains(src[j])
            {
                j += 1;
            }
            // Closing punctuation belongs to the sentence, not the URL.
            while j > i && ".,;:!?)]'".contains(src[j - 1]) {
                j -= 1;
            }
            fill(mask, i, j);
            i = j.max(i + 1);
        } else if src[i] == '@' && i > start && i + 1 < end && src[i - 1].is_ascii_alphanumeric() {
            // E-mail address: the whole run of non-space ASCII around the "@".
            let part = |c: char| c.is_ascii_alphanumeric() || "._-+".contains(c);
            let mut a = i;
            while a > start && part(src[a - 1]) {
                a -= 1;
            }
            let mut b = i + 1;
            while b < end && part(src[b]) {
                b += 1;
            }
            while b > i + 1 && ".-".contains(src[b - 1]) {
                b -= 1;
            }
            fill(mask, a, b);
            i = b.max(i + 1);
        } else {
            i += 1;
        }
    }
}

/// Tags, comments, character references and the contents of `script`, `style`, `code` and
/// `pre` elements.
fn mask_html(src: &[char], mask: &mut [bool]) {
    const RAW: [&str; 4] = ["script", "style", "code", "pre"];
    let n = src.len();
    let mut i = 0;
    while i < n {
        if starts_with(src, i, "<!--") {
            let end = find(src, i, n, "-->").map_or(n, |k| k + 3);
            fill(mask, i, end);
            i = end;
        } else if src[i] == '<'
            && src
                .get(i + 1)
                .is_some_and(|c| c.is_ascii_alphabetic() || "/!?".contains(*c))
        {
            let close = find(src, i, n, ">").map_or(n, |k| k + 1);
            let name: String = src[i + 1..close]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            let end = if RAW.contains(&name.as_str()) {
                let closing = format!("</{name}");
                (close..n)
                    .find(|&k| {
                        (k..)
                            .zip(closing.chars())
                            .all(|(j, p)| src.get(j).is_some_and(|c| c.to_ascii_lowercase() == p))
                    })
                    .and_then(|k| find(src, k, n, ">"))
                    .map_or(n, |k| k + 1)
            } else {
                close
            };
            fill(mask, i, end);
            i = end;
        } else if src[i] == '&' {
            // &amp; &#12354; &#x3042;
            let end = (i + 1..n.min(i + 12)).find(|&k| src[k] == ';');
            match end {
                Some(k)
                    if src[i + 1..k]
                        .iter()
                        .all(|c| c.is_ascii_alphanumeric() || *c == '#')
                        && k > i + 1 =>
                {
                    fill(mask, i, k + 1);
                    i = k + 1;
                }
                _ => i += 1,
            }
        } else {
            i += 1;
        }
    }
}

/// Everything except comment text. Comment markers, decoration (`*`, `/`, `!`) at the start
/// of comment lines and `` `inline code` `` inside comments are masked too.
fn mask_code(src: &[char], mask: &mut [bool], c: Comments) {
    let n = src.len();
    let mut prose = vec![false; n];
    let mut i = 0;
    while i < n {
        let ch = src[i];
        if let Some(l) = c.line
            && starts_with(src, i, l)
        {
            let end = (i..n).find(|&k| src[k] == '\n').unwrap_or(n);
            // "#!" shebangs and "#include"-style directives are not comments worth reading.
            let directive = l == "#"
                && src
                    .get(i + 1)
                    .is_some_and(|x| *x == '!' || x.is_ascii_alphabetic());
            if !directive {
                let mut a = i + l.chars().count();
                while a < end && "/!#-".contains(src[a]) {
                    a += 1;
                }
                prose[a..end].fill(true);
            }
            i = end;
        } else if let Some((open, close)) = c.block
            && starts_with(src, i, open)
        {
            let body = i + open.chars().count();
            let end = find(src, body, n, close).unwrap_or(n);
            prose[body..end].fill(true);
            // Leading "*" decoration on each line of a block comment.
            let mut at_line_start = false;
            for k in body..end {
                match src[k] {
                    '\n' => at_line_start = true,
                    '*' | '!' if at_line_start || k == body => prose[k] = false,
                    ' ' | '\t' => {}
                    _ => at_line_start = false,
                }
            }
            i = (end + close.chars().count()).min(n);
        } else if ch == '"' || ch == '`' || ch == '\'' && c.single_quote_strings {
            // Skip the string so comment markers inside it ("http://") are not comments.
            let mut k = i + 1;
            while k < n && src[k] != ch && (ch == '`' || src[k] != '\n') {
                k += if src[k] == '\\' { 2 } else { 1 };
            }
            i = (k + 1).min(n);
        } else {
            i += 1;
        }
    }
    // Inline code inside comments.
    let mut k = 0;
    while k < n {
        if prose[k] && src[k] == '`' {
            let line_end = (k..n).find(|&j| src[j] == '\n').unwrap_or(n);
            if let Some(close) = (k + 1..line_end).find(|&j| src[j] == '`') {
                prose[k..=close].fill(false);
                k = close + 1;
                continue;
            }
        }
        k += 1;
    }
    for (m, p) in mask.iter_mut().zip(prose) {
        *m |= !p;
    }
}

/// LaTeX commands whose arguments are names or paths, not text.
const LATEX_OPAQUE: &[&str] = &[
    "label",
    "ref",
    "eqref",
    "pageref",
    "cite",
    "citep",
    "citet",
    "includegraphics",
    "input",
    "include",
    "usepackage",
    "documentclass",
    "bibliography",
    "bibliographystyle",
    "url",
    "begin",
    "end",
    "newcommand",
    "renewcommand",
    "setlength",
    "vspace",
    "hspace",
    "color",
    "pagestyle",
    "lstinputlisting",
];
/// Environments whose body is not prose.
const LATEX_RAW: &[&str] = &[
    "equation",
    "equation*",
    "align",
    "align*",
    "eqnarray",
    "gather",
    "gather*",
    "math",
    "displaymath",
    "verbatim",
    "lstlisting",
    "minted",
    "tikzpicture",
    "tabular",
];

fn mask_latex(src: &[char], mask: &mut [bool]) {
    let n = src.len();
    // End of a bracketed group starting at `at` (which holds `open`), nesting-aware.
    let group = |at: usize, open: char, close: char| {
        let mut depth = 0;
        for (k, &ch) in src.iter().enumerate().skip(at) {
            if ch == open {
                depth += 1;
            } else if ch == close {
                depth -= 1;
                if depth == 0 {
                    return k + 1;
                }
            }
        }
        n
    };
    let mut i = 0;
    while i < n {
        let ch = src[i];
        match ch {
            '%' => {
                let end = (i..n).find(|&k| src[k] == '\n').unwrap_or(n);
                fill(mask, i, end);
                i = end;
            }
            '$' => {
                let delim = if src.get(i + 1) == Some(&'$') {
                    "$$"
                } else {
                    "$"
                };
                let body = i + delim.len();
                let end = find(src, body, n, delim).map_or(n, |k| k + delim.len());
                fill(mask, i, end);
                i = end;
            }
            '\\' => {
                let name: String = src[i + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .collect();
                if name.is_empty() {
                    let (end, next) = match src.get(i + 1) {
                        Some('[') => {
                            let e = find(src, i, n, "\\]").map_or(n, |k| k + 2);
                            (e, e)
                        }
                        Some('(') => {
                            let e = find(src, i, n, "\\)").map_or(n, |k| k + 2);
                            (e, e)
                        }
                        // A line break.
                        Some('\\') => (i + 2, i + 2),
                        // An escaped character such as "\%" keeps the character as text.
                        _ => (i + 1, (i + 2).min(n)),
                    };
                    fill(mask, i, end);
                    i = next;
                    continue;
                }
                let mut end = i + 1 + name.len();
                if src.get(end) == Some(&'*') {
                    end += 1;
                }
                if LATEX_OPAQUE.contains(&name.as_str()) {
                    let env_start = end;
                    while matches!(src.get(end), Some('[' | '{')) {
                        end = if src[end] == '[' {
                            group(end, '[', ']')
                        } else {
                            group(end, '{', '}')
                        };
                    }
                    if name == "begin" {
                        let env: String = src[env_start..end]
                            .iter()
                            .filter(|c| !"{}".contains(**c))
                            .collect();
                        let env = env.split('[').next().unwrap_or("").to_string();
                        if LATEX_RAW.contains(&env.as_str()) {
                            let closing = format!("\\end{{{env}}}");
                            end = find(src, end, n, &closing)
                                .map_or(n, |k| k + closing.chars().count());
                        }
                    }
                }
                fill(mask, i, end);
                i = end;
            }
            '{' | '}' | '~' | '&' => {
                mask[i] = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
}

/// `true` for every char that is not prose. Lints touching such chars are dropped.
pub fn mask(src: &[char], format: Format) -> Vec<bool> {
    let mut mask = vec![false; src.len()];
    let lines = lines(src);
    for &(s, e) in &lines {
        mask_urls(src, &mut mask, s, e);
    }
    match format {
        Format::Plain => return mask,
        Format::Html => {
            mask_html(src, &mut mask);
            return mask;
        }
        Format::Latex => {
            mask_latex(src, &mut mask);
            return mask;
        }
        Format::Code(comments) => {
            mask_code(src, &mut mask, comments);
            return mask;
        }
        Format::Markdown => {}
    }

    let line_is =
        |&(s, e): &(usize, usize), t: &str| src[s..e].iter().collect::<String>().trim_end() == t;
    let mut first = 0;
    if lines.first().is_some_and(|l| line_is(l, "---"))
        && let Some(close) =
            (1..lines.len()).find(|&k| line_is(&lines[k], "---") || line_is(&lines[k], "..."))
    {
        fill(&mut mask, 0, lines[close].1);
        first = close + 1;
    }

    let mut fence: Option<(char, usize)> = None;
    let mut in_comment = false;
    for &(s, e) in &lines[first..] {
        let indent = src[s..e].iter().take_while(|c| **c == ' ').count();
        let body = s + indent;
        let run = |c: char| src[body..e].iter().take_while(|x| **x == c).count();
        if let Some((ch, n)) = fence {
            fill(&mut mask, s, e);
            let r = run(ch);
            if indent <= 3 && r >= n && src[body + r..e].iter().all(|c| c.is_whitespace()) {
                fence = None;
            }
            continue;
        }
        if indent <= 3 && body < e && (src[body] == '`' || src[body] == '~') && run(src[body]) >= 3
        {
            fence = Some((src[body], run(src[body])));
            fill(&mut mask, s, e);
            continue;
        }
        // Rules, setext underlines and table separator rows carry no prose.
        if e - body >= 3 && src[body..e].iter().all(|c| "-|:*_= ".contains(*c)) {
            fill(&mut mask, s, e);
            continue;
        }

        // Block prefixes: quotes, headings, list markers, task boxes.
        let mut i = body;
        loop {
            while i < e && src[i] == ' ' {
                i += 1;
            }
            if i < e && src[i] == '>' {
                mask[i] = true;
                i += 1;
            } else {
                break;
            }
        }
        let hashes = src[i..e].iter().take_while(|c| **c == '#').count();
        if (1..=6).contains(&hashes) && src.get(i + hashes).is_none_or(|c| *c == ' ') {
            fill(&mut mask, i, i + hashes);
            i += hashes;
        } else if i + 1 < e && "-*+".contains(src[i]) && src[i + 1] == ' ' {
            mask[i] = true;
            i += 2;
        } else {
            let digits = src[i..e].iter().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0
                && i + digits + 1 < e
                && ".)".contains(src[i + digits])
                && src[i + digits + 1] == ' '
            {
                fill(&mut mask, i, i + digits + 1);
                i += digits + 2;
            }
        }
        if starts_with(src, i, "[ ]") || starts_with(src, i, "[x]") || starts_with(src, i, "[X]") {
            fill(&mut mask, i, i + 3);
            i += 3;
        }
        // Link reference definition: "[id]: target".
        if i < e && src[i] == '[' && find(src, i, e, "]:").is_some() {
            fill(&mut mask, i, e);
            continue;
        }

        let mut open_brackets: Vec<usize> = Vec::new();
        while i < e {
            if in_comment {
                match find(src, i, e, "-->") {
                    Some(k) => {
                        fill(&mut mask, i, k + 3);
                        i = k + 3;
                        in_comment = false;
                    }
                    None => {
                        fill(&mut mask, i, e);
                        i = e;
                    }
                }
                continue;
            }
            let c = src[i];
            match c {
                '\\' => {
                    mask[i] = true;
                    i += 2;
                }
                '`' => {
                    let n = src[i..e].iter().take_while(|x| **x == '`').count();
                    let mut k = i + n;
                    let mut close = None;
                    while k < e {
                        if src[k] == '`' {
                            let m = src[k..e].iter().take_while(|x| **x == '`').count();
                            if m == n {
                                close = Some(k + m);
                                break;
                            }
                            k += m;
                        } else {
                            k += 1;
                        }
                    }
                    match close {
                        Some(end) => {
                            fill(&mut mask, i, end);
                            i = end;
                        }
                        None => i += n,
                    }
                }
                '<' if starts_with(src, i, "<!--") => in_comment = true,
                '<' => {
                    let tag_like = src
                        .get(i + 1)
                        .is_some_and(|n| n.is_ascii_alphabetic() || *n == '/');
                    match find(src, i, e, ">") {
                        Some(k) if tag_like => {
                            fill(&mut mask, i, k + 1);
                            i = k + 1;
                        }
                        _ => i += 1,
                    }
                }
                '!' if src.get(i + 1) == Some(&'[') => {
                    mask[i] = true;
                    i += 1;
                }
                '[' => {
                    open_brackets.push(i);
                    i += 1;
                }
                ']' => {
                    let open = open_brackets.pop();
                    let closer = match src.get(i + 1) {
                        Some('(') => Some(')'),
                        Some('[') => Some(']'),
                        _ => None,
                    };
                    if let (Some(open), Some(closer)) = (open, closer)
                        && let Some(k) = (i + 2..e).find(|&k| src[k] == closer)
                    {
                        mask[open] = true;
                        fill(&mut mask, i, k + 1);
                        i = k + 1;
                    } else {
                        i += 1;
                    }
                }
                '*' | '|' => {
                    mask[i] = true;
                    i += 1;
                }
                '~' if src.get(i + 1) == Some(&'~') => {
                    fill(&mut mask, i, i + 2);
                    i += 2;
                }
                '_' => {
                    let n = src[i..e].iter().take_while(|x| **x == '_').count();
                    let before = i.checked_sub(1).map(|k| src[k]);
                    let after = src.get(i + n).copied();
                    // Underscores inside a word (snake_case) are not emphasis.
                    if !(before.is_some_and(char::is_alphanumeric)
                        && after.is_some_and(char::is_alphanumeric))
                    {
                        fill(&mut mask, i, i + n);
                    }
                    i += n;
                }
                _ => i += 1,
            }
        }
        // Table rows pad cells with spaces.
        if src[s..e].contains(&'|') {
            for k in s..e {
                let near = |j: Option<usize>| j.and_then(|j| src.get(j)).is_some_and(|c| *c == ' ');
                if src[k] == ' ' && (near(k.checked_sub(1)) || near(Some(k + 1))) {
                    mask[k] = true;
                }
            }
        }
    }
    mask
}

fn is_kana(c: char) -> bool {
    ('\u{3040}'..='\u{30FF}').contains(&c) || ('\u{FF66}'..='\u{FF9F}').contains(&c)
}

fn is_han(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
}

fn is_vi_specific(c: char) -> bool {
    matches!(c, 'đ' | 'Đ' | 'ơ' | 'Ơ' | 'ư' | 'Ư' | 'ă' | 'Ă')
        || ('\u{1EA0}'..='\u{1EF9}').contains(&c)
}

/// Language of a run of prose, or `None` when nothing in it is specific to either language.
/// A paragraph is Japanese when it has kana and is not mostly Latin-script words, so a
/// Vietnamese sentence quoting a Japanese word stays Vietnamese.
pub fn prose_lang(chars: impl Iterator<Item = char>) -> Option<Lang> {
    let (mut kana, mut cjk, mut latin, mut vi) = (0usize, 0usize, 0usize, false);
    for c in chars {
        if is_kana(c) {
            kana += 1;
            cjk += 1;
        } else if is_han(c) {
            cjk += 1;
        } else if c.is_alphabetic() {
            latin += 1;
            vi |= is_vi_specific(c);
        }
    }
    // Japanese packs a word into one or two chars, so weigh it against Latin letters.
    if kana > 0 && cjk * 4 >= latin {
        Some(Lang::Ja)
    } else if vi {
        Some(Lang::Vi)
    } else {
        None
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphabetic() && !is_kana(c) && !is_han(c)
}

/// Latin-script words of `run` as `(start, end)`; an apostrophe inside a word belongs to it.
fn latin_words(run: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < run.len() {
        if !is_word_char(run[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < run.len()
            && (is_word_char(run[i])
                || matches!(run[i], '\'' | '’') && i + 1 < run.len() && is_word_char(run[i + 1]))
        {
            i += 1;
        }
        out.push((start, i));
    }
    out
}

#[cfg(feature = "en")]
fn english_word(w: &[char]) -> bool {
    w.iter().all(|c| c.is_ascii() || *c == '’') && crate::en::is_word(w)
}

#[cfg(not(feature = "en"))]
fn english_word(_: &[char]) -> bool {
    false
}

/// Whether the words `(dictionary, vietnamese_like)` of a run read as English.
///
/// Most of them must be in the English dictionary. That alone would accept Vietnamese typed
/// without tone marks ("ban hang tot" are three English words), so some must also be
/// impossible as Vietnamese syllables. `strong` is for a run inside Vietnamese or Japanese
/// text, where loanwords and product names are common: it needs four words and more evidence.
fn english_words(words: &[(bool, bool)], strong: bool) -> bool {
    let n = words.len();
    let known = words.iter().filter(|w| w.0).count();
    let foreign = words.iter().filter(|w| !w.1).count();
    if strong {
        n >= 4 && known * 10 >= n * 8 && foreign * 3 >= n
    } else {
        n >= 1 && known * 10 >= n * 7 && foreign >= 1
    }
}

fn classify(run: &[char]) -> Vec<(bool, bool)> {
    latin_words(run)
        .into_iter()
        .map(|(s, e)| {
            let w = &run[s..e];
            (english_word(w), crate::vi::could_be_syllable(w))
        })
        .collect()
}

/// Whether `prose` reads as English (always `false` without the `en` feature).
pub fn english(prose: &[char], strong: bool) -> bool {
    cfg!(feature = "en") && english_words(&classify(prose), strong)
}

/// [`prose_lang`], or English when nothing is specific to Vietnamese or Japanese.
pub fn text_lang(prose: &[char]) -> Option<Lang> {
    prose_lang(prose.iter().copied()).or_else(|| english(prose, false).then_some(Lang::En))
}

/// What [`only`] writes over inline code.
pub const PLACEHOLDER: char = 'Z';

/// `src` with everything blanked except unmasked text for which `keep` holds. Line breaks
/// stay, so offsets and sentence boundaries do. Inline code or a bare URL in a kept sentence
/// becomes a placeholder word ("ZZZ") rather than a hole, so the sentence around it still
/// parses: `` `x` builds the archive `` keeps its subject.
pub fn only(src: &[char], mask: &[bool], keep: impl Fn(usize) -> bool) -> Vec<char> {
    let mut out: Vec<char> = (0..src.len())
        .map(|i| {
            if src[i] == '\n' || (!mask[i] && keep(i)) {
                src[i]
            } else {
                ' '
            }
        })
        .collect();
    for (s, e) in lines(src) {
        let mut i = s;
        while i < e {
            if !mask[i] {
                i += 1;
                continue;
            }
            let start = i;
            while i < e && mask[i] {
                i += 1;
            }
            let text = |a: usize, b: usize| out[a..b].iter().any(|c| !c.is_whitespace());
            let named = src[start] == '`' || src[start].is_ascii_alphabetic();
            if named && (text(s, start) || text(i, e)) && keep(start) {
                out[start..i].fill(PLACEHOLDER);
            }
        }
    }
    out
}

/// Paragraphs (runs of non-blank lines) as `(start, end, language)`.
pub fn paragraphs(src: &[char], mask: &[bool]) -> Vec<(usize, usize, Option<Lang>)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for (s, e) in lines(src) {
        let blank = src[s..e].iter().all(|c| c.is_whitespace());
        match (blank, open) {
            (false, None) => open = Some(s),
            (true, Some(p)) => {
                out.push((p, s));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(p) = open {
        out.push((p, src.len()));
    }
    out.into_iter()
        .map(|(s, e)| {
            let prose: Vec<char> = (s..e).map(|i| if mask[i] { ' ' } else { src[i] }).collect();
            (s, e, text_lang(&prose))
        })
        .collect()
}

/// Language units: one per line. In prose formats a line with no telltale characters takes
/// the language of its paragraph, so hard-wrapped text stays together while a Japanese line
/// directly under a Vietnamese one (an e-mail, a chat box) is still checked as Japanese.
pub fn units(src: &[char], mask: &[bool], format: Format) -> Vec<(usize, usize, Option<Lang>)> {
    let paragraphs = match format {
        Format::Plain | Format::Markdown => paragraphs(src, mask),
        _ => Vec::new(),
    };
    lines(src)
        .into_iter()
        .map(|(s, e)| {
            let prose: Vec<char> = (s..e).map(|i| if mask[i] { ' ' } else { src[i] }).collect();
            let inherited = paragraphs
                .iter()
                .find(|p| p.0 <= s && s < p.1)
                .and_then(|p| p.2);
            // An English line inside a Vietnamese or Japanese paragraph needs to be clearly
            // English; a wrapped line of loanwords stays with its paragraph.
            let strong = matches!(inherited, Some(Lang::Vi | Lang::Ja));
            let own = prose_lang(prose.iter().copied())
                .or_else(|| english(&prose, strong).then_some(Lang::En));
            (s, (e + 1).min(src.len()), own.or(inherited))
        })
        .collect()
}

/// English phrases inside a Vietnamese or Japanese line `s..e`: runs of ASCII words that pass
/// [`english`] in its strong form, without the non-English words at their edges.
fn embedded_english(
    src: &[char],
    mask: &[bool],
    s: usize,
    e: usize,
    out: &mut Vec<(usize, usize, Lang)>,
) {
    if !cfg!(feature = "en") {
        return;
    }
    let inside = |j: usize| {
        !mask[j]
            && (src[j].is_ascii_alphabetic()
                || matches!(
                    src[j],
                    ' ' | ',' | '.' | '\'' | '’' | '-' | ';' | ':' | '!' | '?'
                ))
    };
    let mut i = s;
    while i < e {
        if !inside(i) {
            i += 1;
            continue;
        }
        let mut start = i;
        while i < e && inside(i) {
            i += 1;
        }
        // The run may begin or end inside a word with a non-ASCII letter ("c" of "cá").
        let mut end = i;
        if start > s && src[start - 1].is_alphabetic() {
            while start < end && src[start].is_ascii_alphabetic() {
                start += 1;
            }
        }
        if end < e && src[end].is_alphabetic() {
            while end > start && src[end - 1].is_ascii_alphabetic() {
                end -= 1;
            }
        }
        // A phrase the Vietnamese pass already claimed (it may contain ASCII words) stays.
        if out.iter().any(|p| p.0 <= start && end <= p.1) {
            continue;
        }
        let run = &src[start..end];
        let spans = latin_words(run);
        let mut words = classify(run);
        let (mut a, mut b) = (0, words.len());
        // An unknown word at the edge is Vietnamese ("xong") unless it cannot be: a
        // misspelled English word ("tomorow") stays in the phrase to be reported.
        while a < b && !words[a].0 && words[a].1 {
            a += 1;
        }
        while b > a && !words[b - 1].0 && words[b - 1].1 {
            b -= 1;
        }
        words.truncate(b);
        if english_words(&words[a..], true) {
            let mut last = start + spans[b - 1].1;
            // Keep the sentence's closing punctuation with it.
            if last < end && matches!(src[last], '.' | '!' | '?') {
                last += 1;
            }
            out.push((start + spans[a].0, last, Lang::En));
        }
    }
}

/// Phrases of another language inside the lines of `units`: a quoted Japanese sentence in a
/// Vietnamese line, Vietnamese words in a Japanese one, or an English sentence in either. A
/// Japanese phrase needs kana and three characters; a Vietnamese one needs a Vietnamese
/// letter and two words; an English one needs four words (see [`english`]).
pub fn embedded(
    src: &[char],
    mask: &[bool],
    units: &[(usize, usize, Option<Lang>)],
) -> Vec<(usize, usize, Lang)> {
    let ja_char = |c: char| {
        is_kana(c)
            || is_han(c)
            || matches!(c, '、' | '。' | '・' | '々' | '！' | '？' | '「' | '」')
    };
    let vi_char =
        |c: char| c == ' ' || matches!(c, ',' | '.' | '-') || (c.is_alphabetic() && !ja_char(c));
    let mut out = Vec::new();
    for &(s, e, lang) in units {
        let Some(main) = lang else { continue };
        let mut i = s;
        while i < e {
            let inside = |j: usize| {
                !mask[j]
                    && match main {
                        Lang::Vi | Lang::En => ja_char(src[j]),
                        Lang::Ja => vi_char(src[j]),
                    }
            };
            if !inside(i) {
                i += 1;
                continue;
            }
            let start = i;
            while i < e && inside(i) {
                i += 1;
            }
            let run = &src[start..i];
            let keep = match main {
                Lang::Vi | Lang::En => {
                    run.iter().any(|&c| is_kana(c))
                        && run.iter().filter(|&&c| is_kana(c) || is_han(c)).count() >= 3
                }
                Lang::Ja => {
                    run.iter().any(|&c| is_vi_specific(c))
                        && run
                            .split(|c| !c.is_alphabetic())
                            .filter(|w| !w.is_empty())
                            .count()
                            >= 2
                }
            };
            if keep {
                let other = match main {
                    Lang::Vi | Lang::En => Lang::Ja,
                    Lang::Ja => Lang::Vi,
                };
                out.push((start, i, other));
            }
        }
        if main != Lang::En {
            embedded_english(src, mask, s, e, &mut out);
        }
    }
    out
}

/// What an inline directive turns off on one line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Off {
    pub all: bool,
    pub rules: Vec<String>,
}

impl Off {
    pub fn covers(&self, rule: &str) -> bool {
        self.all || self.rules.iter().any(|r| r == rule)
    }

    fn add(&mut self, rules: &[String]) {
        if rules.is_empty() {
            self.all = true;
        }
        self.rules.extend(rules.iter().cloned());
    }
}

/// Per-line suppression from `fumint-disable [rules]`, `fumint-enable [rules]`,
/// `fumint-disable-line [rules]` and `fumint-disable-next-line [rules]`, written in any comment
/// syntax. Rules are comma or space separated; none means every rule. A line carrying a
/// directive is itself never linted.
pub fn directives(src: &[char]) -> Vec<Off> {
    const KEYS: [&str; 4] = ["disable-next-line", "disable-line", "disable", "enable"];
    let lines = lines(src);
    let mut out = vec![Off::default(); lines.len()];
    let mut block = Off::default();
    let mut next: Option<Vec<String>> = None;
    for (n, &(s, e)) in lines.iter().enumerate() {
        out[n] = block.clone();
        if let Some(rules) = next.take() {
            out[n].add(&rules);
        }
        let Some(at) = find(src, s, e, "fumint-") else {
            continue;
        };
        let rest: String = src[at + 7..e].iter().collect();
        let Some(key) = KEYS.iter().find(|k| rest.starts_with(**k)) else {
            continue;
        };
        let rules: Vec<String> = rest[key.len()..]
            .split(|c: char| c == ',' || c.is_whitespace())
            .take_while(|t| !t.starts_with("--") && !t.starts_with("*/"))
            .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .map(String::from)
            .collect();
        match *key {
            "disable-next-line" => next = Some(rules),
            "disable-line" => {}
            "disable" => block.add(&rules),
            _ => {
                if rules.is_empty() {
                    block = Off::default();
                } else {
                    block.rules.retain(|r| !rules.contains(r));
                    // "disable" (all) followed by "enable x" cannot be expressed per rule; keep all off.
                }
            }
        }
        out[n].all = true;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prose(text: &str, format: Format) -> String {
        let src: Vec<char> = text.chars().collect();
        let m = mask(&src, format);
        src.iter()
            .zip(m)
            .map(|(c, m)| if m && *c != '\n' { '░' } else { *c })
            .collect()
    }

    #[test]
    fn markdown_masks_markup_and_code() {
        assert_eq!(
            prose(
                "# Tiêu đề\n\n- Dùng `cargo  build` và [tài liệu](https://x.vn/a_b) nhé.\n",
                Format::Markdown
            ),
            "░ Tiêu đề\n\n░ Dùng ░░░░░░░░░░░░░░ và ░tài liệu░░░░░░░░░░░░░░░░░░░ nhé.\n"
        );
        assert_eq!(
            prose(
                "a\n```rust\nlet x  = 1;\n```\n**đậm** snake_case _nghiêng_\n",
                Format::Markdown
            ),
            "a\n░░░░░░░\n░░░░░░░░░░░\n░░░\n░░đậm░░ snake_case ░nghiêng░\n"
        );
        assert_eq!(
            prose(
                "---\ntitle: x\n---\nVăn bản <br> <!-- ghi\nchú --> tiếp\n| a | b |\n|---|---|\n",
                Format::Markdown
            ),
            "░░░\n░░░░░░░░\n░░░\nVăn bản ░░░░ ░░░░░░░░\n░░░░░░░ tiếp\n░ a ░ b ░\n░░░░░░░░░\n"
        );
    }

    #[test]
    fn html_masks_tags_and_raw_elements() {
        assert_eq!(
            prose(
                "<p class=\"a\">Sách <b>hay</b> &amp; rẻ</p><script>var a  = 1;</script><!-- x --><PRE>a  b</PRE>ok",
                Format::Html
            ),
            "░░░░░░░░░░░░░Sách ░░░hay░░░░ ░░░░░ rẻ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░ok"
        );
    }

    #[test]
    fn code_keeps_only_comments() {
        let rust = "/// Sách `cuả  x` tôi.\nlet s = \"http://a  b\"; // ghi chú\n/* khối\n * hai */ let c = 'x';\n";
        assert_eq!(
            prose(rust, Format::from_path("a.rs")),
            "░░░ Sách ░░░░░░░░ tôi.\n░░░░░░░░░░░░░░░░░░░░░░░░░ ghi chú\n░░ khối\n ░ hai ░░░░░░░░░░░░░░░\n"
        );
        let py = "#!/usr/bin/env python\nx = '# không phải'  # ghi chú\n";
        assert_eq!(
            prose(py, Format::from_path("a.py")),
            "░░░░░░░░░░░░░░░░░░░░░\n░░░░░░░░░░░░░░░░░░░░░ ghi chú\n"
        );
    }

    #[test]
    fn latex_keeps_text_arguments() {
        let tex = "\\section{Giới thiệu} % ghi chú\nXem \\ref{fig:a} và $x  = 1$, \\textbf{đậm}.\n\\begin{equation}\na  b\n\\end{equation}\n50\\% ok\n";
        assert_eq!(
            prose(tex, Format::Latex),
            "░░░░░░░░░Giới thiệu░ ░░░░░░░░░\nXem ░░░░░░░░░░░ và ░░░░░░░░, ░░░░░░░░đậm░.\n░░░░░░░░░░░░░░░░\n░░░░\n░░░░░░░░░░░░░░\n50░% ok\n"
        );
    }

    #[test]
    fn plain_text_masks_only_urls() {
        assert_eq!(
            prose(
                "Xem https://fpt.com/a?b=1. `code` *sao*, gửi a.b@fpt.com.vn.",
                Format::Plain
            ),
            "Xem ░░░░░░░░░░░░░░░░░░░░░. `code` *sao*, gửi ░░░░░░░░░░░░░░."
        );
    }

    #[test]
    fn paragraph_languages() {
        let text = "Tôi học tiếng Nhật, từ 食べれる là sai.\n\n朝ご飯を食べる。API を使う。\n\nPlain English here.\n";
        let src: Vec<char> = text.chars().collect();
        let m = mask(&src, Format::Plain);
        let langs: Vec<_> = paragraphs(&src, &m).into_iter().map(|p| p.2).collect();
        let english = cfg!(feature = "en").then_some(Lang::En);
        assert_eq!(langs, [Some(Lang::Vi), Some(Lang::Ja), english]);
    }

    #[test]
    fn directive_scopes() {
        let text = "a\n<!-- fumint-disable-next-line spacing, nfc -->\nb\nc\n// fumint-disable\nd\n/* fumint-enable */\ne";
        let src: Vec<char> = text.chars().collect();
        let d = directives(&src);
        assert!(!d[0].covers("spacing"));
        assert!(d[1].all);
        assert!(d[2].covers("spacing") && d[2].covers("nfc") && !d[2].covers("x"));
        assert!(!d[3].covers("spacing"));
        assert!(d[4].all && d[5].all && d[6].all);
        assert!(!d[7].covers("spacing"));
    }
}
