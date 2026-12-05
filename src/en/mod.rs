//! English: spelling against an embedded word list, and rules for the mistakes that people
//! who write English as a second language make most.
//!
//! Every rule prefers silence to a doubtful report: it looks at a few words of context and
//! fires only where the lexicon rules out the innocent readings.

mod lexicon;
mod spell;

use lexicon::{
    ADJ, ADVERB, COMPARATIVE, GERUND, Lexicon, NOUN, PARTICIPLE, PAST, PLURAL, SUPERLATIVE, THIRD,
    VERB, lexicon,
};

use crate::{Dialect, Lint, LintKind, RuleInfo, Span, Suggestion, lint};

const RULES: &[RuleInfo] = &[
    RuleInfo {
        name: "spelling",
        description: "Flags words that are not in the English word list.",
    },
    RuleInfo {
        name: "dialect",
        description: "Flags spellings of another variety of English than the configured one.",
    },
    RuleInfo {
        name: "capitalization",
        description: "Flags names, languages and the pronoun \"I\" written in lower case.",
    },
    RuleInfo {
        name: "sentence_capitalization",
        description: "Flags a lowercase letter at the start of a sentence.",
    },
    RuleInfo {
        name: "contraction",
        description: "Flags a missing or misplaced apostrophe (dont, my cats name, the Monday's are).",
    },
    RuleInfo {
        name: "repeated_word",
        description: "Flags a word typed twice in a row.",
    },
    RuleInfo {
        name: "a_an",
        description: "Flags \"a\" before a vowel sound and \"an\" before a consonant sound.",
    },
    RuleInfo {
        name: "article",
        description: "Flags a singular noun that is missing its article (is good idea), and an article next to another determiner (the these).",
    },
    RuleInfo {
        name: "agreement",
        description: "Flags a verb that does not agree with its subject (he go, they was).",
    },
    RuleInfo {
        name: "verb_form",
        description: "Flags the wrong verb form after a modal, do, have, be or to (can went, have went, am agree).",
    },
    RuleInfo {
        name: "noun_number",
        description: "Flags singular nouns after plural quantifiers, plurals after singular ones, and plurals of mass nouns.",
    },
    RuleInfo {
        name: "comparison",
        description: "Flags doubled comparatives and superlatives (more better, most easiest).",
    },
    RuleInfo {
        name: "confusion",
        description: "Flags commonly confused words and phrases (its/it's, then/than, could of).",
    },
    RuleInfo {
        name: "split_word",
        description: "Flags one word written as two (my self, every thing).",
    },
    RuleInfo {
        name: "informal",
        description: "Flags spellings of speech and text messages (gonna, wanna, u, thru).",
    },
    RuleInfo {
        name: "comma",
        description: "Flags a missing comma between two clauses (… a product you give …, … but they …).",
    },
    RuleInfo {
        name: "introductory_comma",
        description: "Flags a missing comma after an introductory phrase (For example, However).",
    },
    RuleInfo {
        name: "spacing",
        description: "Flags double spaces, space before punctuation and missing space after it.",
    },
    RuleInfo {
        name: "sentence_length",
        description: "Flags sentences longer than 40 words.",
    },
];

/// Whether `word` is an English word, in any letter case.
pub fn is_word(word: &[char]) -> bool {
    let w: String = word
        .iter()
        .map(|c| if *c == '’' { '\'' } else { *c })
        .collect();
    let lex = lexicon();
    if lex.find(&w).is_some() {
        return true;
    }
    // A possessive is a word when its owner is.
    let w = w
        .strip_suffix("'s")
        .or_else(|| w.strip_suffix("s'").map(|_| &w[..w.len() - 1]))
        .unwrap_or(&w);
    if lex.find(w).is_some() {
        return true;
    }
    let lower = w.to_lowercase();
    let mut c = lower.chars();
    c.next().is_some_and(|f| {
        lex.get(&lower).is_some()
            || lex
                .get(&(f.to_uppercase().collect::<String>() + c.as_str()))
                .is_some()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Number,
    Punct,
    /// Stands for something that is not prose: inline code, a link.
    Opaque,
}

#[derive(Debug, Clone)]
struct Tok {
    start: usize,
    end: usize,
    kind: Kind,
    text: String,
    lower: String,
    /// Whitespace separates this token from the one before.
    spaced: bool,
    /// Line breaks between this token and the one before.
    breaks: usize,
    /// Part of something written without spaces that is not prose: a URL, a path, `a_b`.
    techy: bool,
    /// First token of a sentence, by punctuation or by paragraph.
    starts: bool,
    /// The sentence before ended with `.`, `!` or `?`.
    after_stop: bool,
}

impl Tok {
    fn is(&self, word: &str) -> bool {
        self.kind == Kind::Word && self.lower == word
    }

    fn one_of(&self, words: &[&str]) -> bool {
        self.kind == Kind::Word && words.contains(&self.lower.as_str())
    }

    fn punct(&self, c: char) -> bool {
        self.kind == Kind::Punct && self.text.starts_with(c)
    }

    fn lowercase(&self) -> bool {
        self.text.chars().all(|c| !c.is_uppercase())
    }

    fn all_caps(&self) -> bool {
        self.text.chars().all(|c| !c.is_lowercase())
    }
}

const ABBREVIATIONS: &[&str] = &[
    "e.g", "i.e", "eg", "ie", "etc", "vs", "mr", "mrs", "ms", "dr", "prof", "st", "no", "inc",
    "ltd", "co", "jr", "sr", "fig", "approx", "dept", "est", "vol", "pp", "cf", "al", "a.m", "p.m",
    "am", "pm", "u.s", "u.k",
];

fn tokenize(src: &[char]) -> Vec<Tok> {
    let mut toks: Vec<Tok> = Vec::new();
    let mut i = 0;
    let (mut spaced, mut breaks) = (true, 0);
    let apostrophe = |c: char| c == '\'' || c == '’' || c == '`' || c == '´';
    while i < src.len() {
        let c = src[i];
        if c.is_whitespace() {
            spaced = true;
            breaks += usize::from(c == '\n');
            i += 1;
            continue;
        }
        let start = i;
        let kind = if c.is_alphabetic() {
            while i < src.len()
                && (src[i].is_alphabetic()
                    || apostrophe(src[i])
                        && i + 1 < src.len()
                        && src[i + 1].is_alphabetic()
                        && src[i - 1].is_alphabetic())
            {
                i += 1;
            }
            if i - start >= 2 && src[start..i].iter().all(|c| *c == crate::doc::PLACEHOLDER) {
                Kind::Opaque
            } else {
                Kind::Word
            }
        } else if c.is_numeric() {
            while i < src.len()
                && (src[i].is_numeric()
                    || matches!(src[i], '.' | ',') && i + 1 < src.len() && src[i + 1].is_numeric())
            {
                i += 1;
            }
            Kind::Number
        } else {
            i += 1;
            Kind::Punct
        };
        let text: String = src[start..i]
            .iter()
            .map(|c| if *c == '’' { '\'' } else { *c })
            .collect();
        toks.push(Tok {
            start,
            end: i,
            kind,
            lower: text.to_lowercase(),
            text,
            spaced,
            breaks,
            techy: false,
            starts: false,
            after_stop: false,
        });
        (spaced, breaks) = (false, 0);
    }
    // Runs written without spaces.
    let mut a = 0;
    while a < toks.len() {
        let mut b = a + 1;
        while b < toks.len() && !toks[b].spaced {
            b += 1;
        }
        let run = &toks[a..b];
        let alnum = |t: &Tok| t.kind != Kind::Punct;
        let techy = run.iter().enumerate().any(|(k, t)| match t.kind {
            Kind::Number => run.iter().any(|t| t.kind == Kind::Word),
            Kind::Punct => {
                let c = t.text.chars().next().unwrap_or(' ');
                "@/\\_=#<>{}[]|~^`$+*&%".contains(c)
                    || matches!(c, '.' | ':')
                        && k > 0
                        && k + 1 < run.len()
                        && alnum(&run[k - 1])
                        && alnum(&run[k + 1])
            }
            _ => false,
        });
        if techy {
            for t in &mut toks[a..b] {
                t.techy = true;
            }
        }
        a = b;
    }
    // Sentence starts.
    let mut k = 0;
    while k < toks.len() {
        if toks[k].kind == Kind::Punct {
            k += 1;
            continue;
        }
        // The nearest token before that is not a closing quote or bracket.
        let mut p = k;
        let mut gap = toks[k].spaced;
        let mut lines = toks[k].breaks;
        while p > 0
            && toks[p - 1].kind == Kind::Punct
            && "\"')]”’".contains(toks[p - 1].text.as_str())
        {
            p -= 1;
            gap |= toks[p].spaced;
            lines += toks[p].breaks;
        }
        let stop = p > 0 && gap && {
            let s = &toks[p - 1];
            let abbreviation = s.punct('.')
                && p >= 2
                && !s.spaced
                && (toks[p - 2].techy
                    || toks[p - 2].kind == Kind::Word
                        && (toks[p - 2].text.chars().count() == 1
                            || ABBREVIATIONS.contains(&toks[p - 2].lower.as_str()))
                    || toks[p - 2].punct('.'));
            (s.punct('.') || s.punct('!') || s.punct('?')) && !abbreviation
        };
        // A line that begins with a capital begins a sentence, though the line before ended
        // without a full stop; a line cut after a comma goes on.
        let fresh_line = lines == 1
            && toks[k].kind == Kind::Word
            && toks[k].text.chars().next().is_some_and(char::is_uppercase)
            && toks[k].text != "I"
            && !(p > 0
                && (toks[p - 1].punct(',')
                    || toks[p - 1].kind == Kind::Word
                        && toks[p - 1].lowercase()
                        && toks[p - 1].text.chars().count() <= 3));
        if p == 0 || lines >= 2 || stop || fresh_line {
            toks[k].starts = true;
            toks[k].after_stop = stop;
        }
        k += 1;
    }
    if let Some(first) = toks.first_mut() {
        first.starts = true;
    }
    toks
}

const MODALS: &[&str] = &[
    "can",
    "could",
    "will",
    "would",
    "shall",
    "should",
    "may",
    "might",
    "must",
    "cannot",
    "can't",
    "couldn't",
    "won't",
    "wouldn't",
    "shouldn't",
    "mustn't",
    "i'll",
    "you'll",
    "he'll",
    "she'll",
    "it'll",
    "we'll",
    "they'll",
];
const DO: &[&str] = &["do", "does", "did"];
const DO_NOT: &[&str] = &["don't", "doesn't", "didn't"];
const HAVE: &[&str] = &[
    "have", "has", "had", "haven't", "hasn't", "hadn't", "i've", "you've", "we've", "they've",
];
const BE: &[&str] = &[
    "am", "is", "are", "was", "were", "isn't", "aren't", "wasn't", "weren't", "i'm", "you're",
    "he's", "she's", "it's", "we're", "they're",
];
const MID_ADVERBS: &[&str] = &[
    "not",
    "never",
    "always",
    "also",
    "just",
    "even",
    "still",
    "really",
    "often",
    "usually",
    "already",
    "ever",
    "only",
    "easily",
    "probably",
    "actually",
    "certainly",
    "definitely",
    "sometimes",
    "simply",
];
/// Verbs and adjectives after which a clause is in the subjunctive ("I suggest he go").
const SUBJUNCTIVE: &[&str] = &[
    "suggest",
    "suggests",
    "suggested",
    "recommend",
    "recommends",
    "recommended",
    "insist",
    "insists",
    "insisted",
    "demand",
    "demands",
    "demanded",
    "request",
    "requests",
    "requested",
    "require",
    "requires",
    "required",
    "ask",
    "asks",
    "asked",
    "propose",
    "proposes",
    "proposed",
    "important",
    "essential",
    "necessary",
    "vital",
    "imperative",
    "crucial",
    "lest",
    "rather",
    "let",
    "lets",
    "make",
    "makes",
    "made",
    "help",
    "helps",
    "helped",
    "see",
    "saw",
    "watch",
    "watched",
    "hear",
    "heard",
    "have",
    "had",
];
const CLAUSE_OPENERS: &[&str] = &[
    "because", "if", "when", "that", "so", "but", "and", "while", "although", "though", "since",
    "as", "then", "whether", "unless", "until", "before", "after", "once", "where",
];
/// Nouns that take a plural verb or either.
const COLLECTIVE: &[&str] = &[
    "police",
    "people",
    "staff",
    "team",
    "family",
    "majority",
    "minority",
    "rest",
    "couple",
    "pair",
    "number",
    "lot",
    "public",
    "audience",
    "crowd",
    "group",
    "government",
    "company",
    "data",
    "media",
    "fish",
    "sheep",
    "deer",
    "youth",
    "cattle",
    "personnel",
    "faculty",
    "committee",
    "class",
    "enemy",
    "army",
    "band",
    "crew",
    "jury",
    "half",
    "variety",
    "series",
    "species",
    "aircraft",
    "percent",
    "bunch",
    "press",
    "elite",
    "cast",
    "party",
    "board",
    "panel",
    "club",
    "council",
    "department",
    "generation",
    "management",
    "opposition",
    "population",
    "union",
    "kind",
    "sort",
    "type",
    "all",
    "most",
    "some",
    "any",
    "none",
    "other",
    "many",
    "few",
    "best",
    "same",
    "first",
    "last",
    "dozen",
    "hundred",
    "thousand",
    "million",
    "billion",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "gang",
    "clan",
    "tribe",
    "squad",
    "fleet",
    "pack",
    "following",
    "who",
    "which",
    "that",
    "what",
];
const NUMBERS: &[&str] = &[
    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
];
const MASS_NOUNS: &[&str] = &[
    "advice",
    "information",
    "knowledge",
    "homework",
    "equipment",
    "furniture",
    "luggage",
    "baggage",
    "feedback",
    "evidence",
    "software",
    "hardware",
    "traffic",
    "stuff",
    "scenery",
    "machinery",
    "jewelry",
    "pollution",
    "electricity",
    "garbage",
    "rubbish",
    "luck",
    "fun",
    "money",
    "progress",
    "research",
    "news",
];
/// Past forms that are also the base of an unrelated, rarer verb ("to saw wood").
const PAST_HOMOGRAPHS: &[&str] = &["saw", "found", "felt", "fell", "left"];
/// Verbs that do not take "be" before their base form ("I am agree").
const NOT_AFTER_BE: &[&str] = &[
    "agree",
    "disagree",
    "exist",
    "happen",
    "occur",
    "depend",
    "belong",
    "prefer",
    "understand",
    "think",
    "believe",
    "know",
    "seem",
];

/// (two words, the one word they should be)
const JOIN: &[(&str, &str, &str)] = &[
    ("up", "hill", "uphill"),
    ("over", "night", "overnight"),
    ("before", "hand", "beforehand"),
    ("down", "hill", "downhill"),
    ("up", "stairs", "upstairs"),
    ("down", "stairs", "downstairs"),
    ("down", "town", "downtown"),
    ("bus", "boy", "busboy"),
    ("bus", "boys", "busboys"),
    ("sales", "person", "salesperson"),
    ("sales", "persons", "salespersons"),
    ("sales", "man", "salesman"),
    ("sales", "men", "salesmen"),
    ("boy", "friend", "boyfriend"),
    ("girl", "friend", "girlfriend"),
    ("web", "site", "website"),
    ("pass", "word", "password"),
    ("now", "days", "nowadays"),
    ("my", "self", "myself"),
    ("your", "self", "yourself"),
    ("him", "self", "himself"),
    ("her", "self", "herself"),
    ("it", "self", "itself"),
    ("our", "selves", "ourselves"),
    ("them", "selves", "themselves"),
    ("them", "self", "themselves"),
    ("your", "selves", "yourselves"),
    ("every", "thing", "everything"),
    ("every", "body", "everybody"),
    ("every", "where", "everywhere"),
    ("some", "thing", "something"),
    ("some", "one", "someone"),
    ("some", "body", "somebody"),
    ("some", "where", "somewhere"),
    ("some", "times", "sometimes"),
    ("some", "how", "somehow"),
    ("any", "thing", "anything"),
    ("any", "body", "anybody"),
    ("any", "where", "anywhere"),
    ("with", "out", "without"),
    ("through", "out", "throughout"),
    ("there", "fore", "therefore"),
    ("be", "cause", "because"),
    ("to", "day", "today"),
    ("to", "night", "tonight"),
    ("to", "morrow", "tomorrow"),
    ("to", "gether", "together"),
    ("al", "ready", "already"),
    ("al", "most", "almost"),
    ("al", "so", "also"),
    ("al", "ways", "always"),
    ("al", "though", "although"),
    ("class", "room", "classroom"),
    ("class", "rooms", "classrooms"),
    ("home", "work", "homework"),
    ("week", "end", "weekend"),
    ("week", "ends", "weekends"),
    ("birth", "day", "birthday"),
    ("grand", "mother", "grandmother"),
    ("grand", "father", "grandfather"),
    ("grand", "parents", "grandparents"),
    ("foot", "ball", "football"),
    ("basket", "ball", "basketball"),
    ("note", "book", "notebook"),
    ("text", "book", "textbook"),
    ("text", "books", "textbooks"),
    ("key", "board", "keyboard"),
    ("pass", "word", "password"),
    ("web", "site", "website"),
    ("web", "sites", "websites"),
    ("air", "port", "airport"),
    ("mean", "while", "meanwhile"),
    ("out", "side", "outside"),
    ("up", "stairs", "upstairs"),
    ("down", "stairs", "downstairs"),
    ("down", "load", "download"),
    ("up", "load", "upload"),
    ("break", "fast", "breakfast"),
    ("bed", "room", "bedroom"),
    ("bath", "room", "bathroom"),
    ("class", "mate", "classmate"),
    ("class", "mates", "classmates"),
    ("team", "mate", "teammate"),
    ("room", "mate", "roommate"),
    ("girl", "friend", "girlfriend"),
    ("boy", "friend", "boyfriend"),
    ("child", "hood", "childhood"),
    ("life", "style", "lifestyle"),
    ("an", "other", "another"),
    ("where", "as", "whereas"),
    ("what", "ever", "whatever"),
    ("when", "ever", "whenever"),
    ("who", "ever", "whoever"),
    ("where", "ever", "wherever"),
    ("further", "more", "furthermore"),
    ("under", "stand", "understand"),
    ("no", "where", "nowhere"),
    ("head", "phones", "headphones"),
    ("work", "place", "workplace"),
    ("wild", "life", "wildlife"),
    ("tooth", "paste", "toothpaste"),
    ("now", "days", "nowadays"),
    ("house", "work", "housework"),
    ("feed", "back", "feedback"),
    ("e", "mail", "email"),
    ("half", "way", "halfway"),
    ("any", "were", "anywhere"),
];

/// (wrong phrase, replacement, what is wrong)
const PHRASES: &[(&str, &str, &str)] = &[
    ("could of", "could have", "\"of\" for \"have\""),
    ("int he", "in the", "the space is one letter late"),
    (
        "the boarder with",
        "the border with",
        "a boarder is a lodger; a border divides",
    ),
    (
        "the boarder between",
        "the border between",
        "a boarder is a lodger; a border divides",
    ),
    (
        "of the boarder",
        "of the border",
        "a boarder is a lodger; a border divides",
    ),
    (
        "across the boarder",
        "across the border",
        "a boarder is a lodger; a border divides",
    ),
    (
        "cross the boarder",
        "cross the border",
        "a boarder is a lodger; a border divides",
    ),
    (
        "boarder patrol",
        "border patrol",
        "a boarder is a lodger; a border divides",
    ),
    (
        "boarder control",
        "border control",
        "a boarder is a lodger; a border divides",
    ),
    (
        "boarder crossing",
        "border crossing",
        "a boarder is a lodger; a border divides",
    ),
    ("should of", "should have", "\"of\" for \"have\""),
    ("would of", "would have", "\"of\" for \"have\""),
    ("must of", "must have", "\"of\" for \"have\""),
    ("might of", "might have", "\"of\" for \"have\""),
    (
        "in the other hand",
        "on the other hand",
        "the idiom is \"on the other hand\"",
    ),
    (
        "in other hand",
        "on the other hand",
        "the idiom is \"on the other hand\"",
    ),
    (
        "in another hand",
        "on the other hand",
        "the idiom is \"on the other hand\"",
    ),
    (
        "on another hand",
        "on the other hand",
        "the idiom is \"on the other hand\"",
    ),
    ("depend of", "depend on", "\"depend\" takes \"on\""),
    ("depends of", "depends on", "\"depend\" takes \"on\""),
    ("depending of", "depending on", "\"depend\" takes \"on\""),
    (
        "discuss about",
        "discuss",
        "\"discuss\" takes no preposition",
    ),
    (
        "discussed about",
        "discussed",
        "\"discuss\" takes no preposition",
    ),
    ("married with", "married to", "\"married\" takes \"to\""),
    ("each others", "each other", "\"each other\" has no plural"),
    ("a lots of", "a lot of", "\"a lot of\" or \"lots of\""),
    ("despite of", "despite", "\"despite\" takes no preposition"),
    ("even thought", "even though", "\"thought\" for \"though\""),
    (
        "look forward to see",
        "look forward to seeing",
        "\"look forward to\" takes an -ing form",
    ),
    (
        "looking forward to see",
        "looking forward to seeing",
        "\"look forward to\" takes an -ing form",
    ),
    (
        "look forward to hear",
        "look forward to hearing",
        "\"look forward to\" takes an -ing form",
    ),
    (
        "looking forward to hear",
        "looking forward to hearing",
        "\"look forward to\" takes an -ing form",
    ),
    (
        "looking forward to meet",
        "looking forward to meeting",
        "\"look forward to\" takes an -ing form",
    ),
    (
        "look forward to meet",
        "look forward to meeting",
        "\"look forward to\" takes an -ing form",
    ),
    ("as same as", "the same as", "the phrase is \"the same as\""),
    ("same like", "same as", "the phrase is \"the same as\""),
    (
        "explain me",
        "explain to me",
        "\"explain\" takes \"to\" before a person",
    ),
    (
        "return back",
        "return",
        "\"return\" already means going back",
    ),
    (
        "repeat again",
        "repeat",
        "\"repeat\" already means doing it again",
    ),
    (
        "can able to",
        "can",
        "\"can\" and \"able to\" say the same thing",
    ),
    (
        "could able to",
        "could",
        "\"could\" and \"able to\" say the same thing",
    ),
    (
        "is consist of",
        "consists of",
        "\"consist\" takes no \"be\"",
    ),
    (
        "are consist of",
        "consist of",
        "\"consist\" takes no \"be\"",
    ),
    (
        "different with",
        "different from",
        "\"different\" takes \"from\"",
    ),
    (
        "since many years",
        "for many years",
        "\"for\" gives a length of time",
    ),
    (
        "today morning",
        "this morning",
        "the phrase is \"this morning\"",
    ),
    (
        "yesterday night",
        "last night",
        "the phrase is \"last night\"",
    ),
    (
        "in nowadays",
        "nowadays",
        "\"nowadays\" takes no preposition",
    ),
    ("now a days", "nowadays", "\"nowadays\" is one word"),
    (
        "all of sudden",
        "all of a sudden",
        "the phrase is \"all of a sudden\"",
    ),
    ("is suppose to", "is supposed to", "\"supposed to\""),
    ("are suppose to", "are supposed to", "\"supposed to\""),
    ("was suppose to", "was supposed to", "\"supposed to\""),
    ("were suppose to", "were supposed to", "\"supposed to\""),
    ("am suppose to", "am supposed to", "\"supposed to\""),
    (
        "never the less",
        "nevertheless",
        "\"nevertheless\" is one word",
    ),
    (
        "none the less",
        "nonetheless",
        "\"nonetheless\" is one word",
    ),
    ("a part from", "apart from", "\"apart from\""),
    ("thanks god", "thank God", "the phrase is \"thank God\""),
    (
        "more and more better",
        "better and better",
        "a doubled comparative",
    ),
    (
        "according with",
        "according to",
        "\"according\" takes \"to\"",
    ),
    ("listen music", "listen to music", "\"listen\" takes \"to\""),
    (
        "listening music",
        "listening to music",
        "\"listen\" takes \"to\"",
    ),
    ("by my own", "on my own", "the phrase is \"on my own\""),
    (
        "in my point of view",
        "from my point of view",
        "the phrase is \"from my point of view\"",
    ),
    (
        "did not had",
        "did not have",
        "the base form follows \"did\"",
    ),
    ("the most of", "most of", "\"most of\" takes no article"),
    ("got use to", "got used to", "\"used to\""),
    ("get use to", "get used to", "\"used to\""),
    ("getting use to", "getting used to", "\"used to\""),
    ("am use to", "am used to", "\"used to\""),
    ("is use to", "is used to", "\"used to\""),
    ("are use to", "are used to", "\"used to\""),
    ("was use to", "was used to", "\"used to\""),
    ("were use to", "were used to", "\"used to\""),
    ("a least", "at least", "the phrase is \"at least\""),
    (
        "points of views",
        "points of view",
        "only \"point\" takes the plural",
    ),
    (
        "point of views",
        "points of view",
        "only \"point\" takes the plural",
    ),
    ("the another", "another", "\"another\" takes no article"),
    (
        "allows to",
        "allows us to",
        "\"allow\" needs an object: allows someone to do, or allows doing",
    ),
    (
        "allow to",
        "allow us to",
        "\"allow\" needs an object: allow someone to do, or allow doing",
    ),
    (
        "most of people",
        "most people",
        "\"most people\", or \"most of the people\"",
    ),
    (
        "almost people",
        "most people",
        "\"almost\" is an adverb; \"most\" counts",
    ),
    (
        "almost of",
        "most of",
        "\"almost\" is an adverb; \"most\" counts",
    ),
];

/// (phrase that opens a sentence, whether any next word will do)
const INTRODUCTIONS: &[(&str, bool)] = &[
    ("for example", true),
    ("in my opinion", true),
    ("first of all", true),
    ("secondly", true),
    ("firstly", true),
    ("thirdly", true),
    ("in general", false),
    ("in fact", false),
    ("of course", false),
    ("nowadays", false),
    ("in this case", false),
    ("unfortunately", false),
    ("fortunately", false),
    ("in short", true),
    ("in summary", true),
    ("to sum up", true),
    ("thus", false),
    ("finally", false),
    ("for instance", true),
    ("in addition", false),
    ("on the other hand", true),
    ("in conclusion", true),
    ("as a result", false),
    ("in contrast", false),
    ("in other words", true),
    ("therefore", true),
    ("moreover", true),
    ("furthermore", true),
    ("nevertheless", true),
    ("consequently", true),
    ("additionally", true),
    ("however", false),
    ("also", false),
    ("second", false),
    ("third", false),
    ("yes", false),
    ("in my view", true),
    ("from my point of view", true),
    ("in my point of view", true),
    ("as far as i am concerned", true),
    ("to begin with", true),
    ("last but not least", true),
    ("for this reason", true),
    ("for these reasons", true),
    ("on the contrary", true),
    ("on the one hand", true),
    ("to conclude", true),
    ("all in all", true),
    ("in simple words", true),
    ("in reality", false),
    ("in the end", false),
    ("at the same time", false),
    ("in particular", false),
    ("otherwise", false),
    ("indeed", false),
    ("personally", false),
    ("hopefully", false),
];
const AFTER_INTRODUCTION: &[&str] = &[
    "the", "a", "an", "this", "these", "those", "there", "i", "we", "they", "he", "she", "it",
    "some", "many", "most", "if", "when", "people", "my", "our",
];

const CONTRACTIONS: &[(&str, &str)] = &[
    ("dont", "don't"),
    ("doesnt", "doesn't"),
    ("didnt", "didn't"),
    ("isnt", "isn't"),
    ("arent", "aren't"),
    ("wasnt", "wasn't"),
    ("werent", "weren't"),
    ("cant", "can't"),
    ("couldnt", "couldn't"),
    ("shouldnt", "shouldn't"),
    ("wouldnt", "wouldn't"),
    ("wont", "won't"),
    ("havent", "haven't"),
    ("hasnt", "hasn't"),
    ("hadnt", "hadn't"),
    ("im", "I'm"),
    ("ive", "I've"),
    ("youre", "you're"),
    ("youve", "you've"),
    ("youll", "you'll"),
    ("theyre", "they're"),
    ("theyve", "they've"),
    ("theyll", "they'll"),
    ("weve", "we've"),
    ("thats", "that's"),
    ("whats", "what's"),
    ("hes", "he's"),
    ("shes", "she's"),
    ("aint", "ain't"),
    ("heres", "here's"),
    ("theres", "there's"),
    ("wheres", "where's"),
    ("itll", "it'll"),
];

const NEGATIONS: &[&str] = &[
    "don't",
    "doesn't",
    "didn't",
    "isn't",
    "aren't",
    "wasn't",
    "weren't",
    "can't",
    "couldn't",
    "shouldn't",
    "wouldn't",
    "won't",
    "haven't",
    "hasn't",
    "hadn't",
    "mustn't",
    "needn't",
];

const FUNCTION_WORDS: &[&str] = &[
    "the", "a", "an", "to", "of", "in", "on", "at", "by", "for", "with", "from", "as", "into",
    "onto", "over", "under", "about", "after", "before", "between", "through", "during", "without",
    "within", "against", "among", "toward", "towards", "upon", "and", "or", "but", "nor", "so",
    "yet", "if", "because", "although", "though", "while", "when", "where", "that", "which", "who",
    "whom", "whose", "what", "this", "these", "those", "he", "she", "it", "they", "we", "you", "i",
    "me", "him", "her", "us", "them", "my", "your", "his", "its", "our", "their", "not", "no",
    "is", "are", "was", "were", "am", "be", "been", "being", "have", "has", "had", "do", "does",
    "did", "can", "could", "will", "would", "shall", "should", "may", "might", "must", "there",
    "here", "than", "then", "very", "too", "also", "just",
];

/// A known word with a letter held down ("sooo" for "so").
fn stretched(lower: &str, lex: &Lexicon) -> bool {
    let c: Vec<char> = lower.chars().collect();
    // Three of a letter can be a slip ("willl"); it is emphasis when one is meant ("sooo"),
    // and four always are ("waaaay").
    let run = |n: usize| c.windows(n).any(|w| w.iter().all(|x| *x == w[0]));
    if !run(3) {
        return false;
    }
    let squeeze = |keep: usize| {
        let mut out = String::new();
        let mut run = 0;
        for (i, ch) in c.iter().enumerate() {
            run = if i > 0 && c[i - 1] == *ch { run + 1 } else { 1 };
            if run <= keep {
                out.push(*ch);
            }
        }
        out
    };
    lex.get(&squeeze(1)).is_some() || run(4) && lex.get(&squeeze(2)).is_some()
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn replace(tok: &Tok, to: &str) -> Suggestion {
    Suggestion::replace_with_match_case(chars(to), &chars(&tok.text))
}

/// Whether `a` or `an` goes before this token; `None` when it cannot be told.
fn takes_an(t: &Tok) -> Option<bool> {
    let w = t.lower.as_str();
    match t.kind {
        Kind::Number => {
            let digits: String = t.text.chars().take_while(char::is_ascii_digit).collect();
            if digits.len() != t.text.len() {
                return None;
            }
            return Some(digits.starts_with('8') || digits == "11" || digits == "18");
        }
        Kind::Word if !t.techy && w.chars().count() > 1 && w.is_ascii() => {}
        _ => return None,
    }
    if t.all_caps() {
        // An initialism is read letter by letter, an acronym as a word; only the letters that
        // sound the same both ways are safe.
        return match w.as_bytes()[0] {
            b'a' | b'e' | b'i' | b'o' => Some(true),
            b'u' => Some(false),
            b'f' | b'h' | b'l' | b'm' | b'n' | b'r' | b's' | b'x' => None,
            _ => Some(false),
        };
    }
    let starts = |p: &[&str]| p.iter().any(|p| w.starts_with(p));
    Some(match w.as_bytes()[0] {
        b'u' => {
            let you = starts(&[
                "uni", "use", "usa", "usu", "uti", "ute", "uto", "ura", "uro", "uri", "ure", "ubi",
                "uk", "ufo", "uke", "ukr", "user",
            ]) && !starts(&["unin", "unim", "unidentif", "unis", "unill", "unid"])
                || starts(&["unison", "unisex", "unidirect"]);
            !you
        }
        b'e' => !starts(&["eu", "ew"]),
        b'o' => !(w == "one" || w == "once" || starts(&["ones", "one-"])),
        b'a' | b'i' => true,
        // "an Xbox", "an x-ray".
        b'x' if !matches!(
            w.as_bytes().get(1),
            Some(b'a' | b'e' | b'i' | b'o' | b'u' | b'y')
        ) =>
        {
            return None;
        }
        b'h' => {
            if starts(&["herb", "histor", "homage", "hotel"]) {
                return None;
            }
            starts(&["hour", "honest", "honor", "honour", "heir"])
        }
        _ => false,
    })
}

pub struct Linter {
    regions: u8,
    disabled: Vec<&'static str>,
}

type Found = Vec<(&'static str, Lint)>;

struct Ctx<'a> {
    toks: &'a [Tok],
    lex: &'static Lexicon,
    out: Found,
}

impl Ctx<'_> {
    fn word(&self, i: usize) -> Option<&Tok> {
        self.toks
            .get(i)
            .filter(|t| t.kind == Kind::Word && !t.techy)
    }

    /// The word after `i` in the same sentence and on the same line of thought: no
    /// punctuation in between.
    fn next(&self, i: usize) -> Option<&Tok> {
        self.word(i + 1).filter(|t| !t.starts && t.spaced)
    }

    fn prev(&self, i: usize) -> Option<&Tok> {
        if i == 0 || self.toks[i].starts || !self.toks[i].spaced {
            return None;
        }
        self.word(i - 1)
    }

    /// What the word can be. The word list tags the commonest words of the language with
    /// every rare use they have ("to" as an adjective), so those are function words only.
    fn flags(&self, t: &Tok) -> u16 {
        if FUNCTION_WORDS.contains(&t.lower.as_str()) {
            return lexicon::OTHER;
        }
        self.lex.flags(&t.lower)
    }

    /// Index of the first token of the sentence that holds token `i`.
    fn sentence_start(&self, i: usize) -> usize {
        (0..=i).rev().find(|k| self.toks[*k].starts).unwrap_or(0)
    }

    /// Whether one of `words` is among the `n` words before `i` in its sentence.
    fn before(&self, i: usize, n: usize, words: &[&[&str]]) -> bool {
        let start = self.sentence_start(i);
        (start..i)
            .rev()
            .take(n)
            .any(|k| words.iter().any(|w| self.toks[k].one_of(w)))
    }

    fn push(
        &mut self,
        rule: &'static str,
        span: Span,
        kind: LintKind,
        message: String,
        fix: Vec<Suggestion>,
    ) {
        self.out.push((rule, lint(span, kind, message, fix)));
    }

    fn flag(
        &mut self,
        rule: &'static str,
        i: usize,
        kind: LintKind,
        message: String,
        to: Option<String>,
    ) {
        let t = &self.toks[i];
        let fix = to.map(|to| vec![replace(t, &to)]).unwrap_or_default();
        self.push(rule, Span::new(t.start, t.end), kind, message, fix);
    }

    /// Skips adverbs like "not" and "always" after `i`; returns the index of the next word.
    fn after_adverbs(&self, mut i: usize) -> Option<usize> {
        for _ in 0..3 {
            let t = self.next(i)?;
            if !t.one_of(MID_ADVERBS) {
                return Some(i + 1);
            }
            i += 1;
        }
        None
    }

    /// A noun cannot follow here, so a word that is a noun or adjective as well is a verb.
    fn starts_noun_phrase(&self, i: usize) -> bool {
        self.toks.get(i).is_some_and(|t| {
            !t.starts
                && t.spaced
                && (t.kind == Kind::Opaque
                    || t.kind == Kind::Word && self.flags(t) & (NOUN | PLURAL | ADJ | GERUND) != 0)
        })
    }
}

impl Linter {
    pub fn new(dialect: Dialect) -> Self {
        Self {
            regions: match dialect {
                Dialect::American => 1,
                Dialect::British | Dialect::Indian => 2,
                Dialect::Canadian => 8,
                Dialect::Australian => 16,
            },
            disabled: Vec::new(),
        }
    }

    /// Turn a rule off by name. Unknown names are ignored.
    pub fn disable(mut self, name: &str) -> Self {
        if let Some(r) = RULES.iter().find(|r| r.name == name) {
            self.disabled.push(r.name);
        }
        self
    }

    pub fn rules() -> &'static [RuleInfo] {
        RULES
    }

    /// Lint `src` as plain English. Spans are `char` offsets into `src`.
    pub fn lint_tagged(&self, src: &[char]) -> Vec<(&'static str, Lint)> {
        let toks = tokenize(src);
        let mut c = Ctx {
            toks: &toks,
            lex: lexicon(),
            out: Vec::new(),
        };
        self.spelling(&mut c);
        capitalization(&mut c);
        repeated(&mut c);
        articles(&mut c);
        missing_articles(&mut c);
        agreement(&mut c);
        verb_forms(&mut c);
        noun_number(&mut c);
        comparison(&mut c);
        confusion(&mut c);
        phrases(&mut c);
        auxiliaries(&mut c);
        more_confusion(&mut c);
        introductions(&mut c);
        informal(&mut c);
        prefixes(&mut c);
        homophones(&mut c);
        slips(&mut c);
        apostrophes(&mut c);
        commas(&mut c);
        garbled(&mut c);
        abbreviations(&mut c, src);
        spacing(&mut c, src);
        sentence_length(&mut c);
        let mut out = c.out;
        out.retain(|(rule, _)| !self.disabled.contains(rule));
        // One report per place. A capital at the start of the sentence is the least of the
        // problems a word can have, so it yields to any other.
        out.sort_by_key(|(rule, l)| (*rule == "sentence_capitalization", l.span.start, l.span.end));
        let mut kept: Found = Vec::new();
        for (rule, l) in out {
            let clash = kept.iter().any(|(r, k)| {
                // A comma after a word and another word in its place are not rivals.
                let inserts =
                    |x: &Lint| matches!(x.suggestions.first(), Some(Suggestion::InsertAfter(_)));
                *r != "sentence_length"
                    && rule != "sentence_length"
                    && !(inserts(k) != inserts(&l)
                        && (*r == "sentence_capitalization" || rule == "sentence_capitalization"))
                    && k.span.start < l.span.end
                    && l.span.start < k.span.end
            });
            if !clash {
                kept.push((rule, l));
            }
        }
        kept.sort_by_key(|(_, l)| (l.span.start, l.span.end));
        kept
    }

    fn spelling(&self, c: &mut Ctx) {
        let lex = c.lex;
        for i in 0..c.toks.len() {
            let t = &c.toks[i];
            if t.kind != Kind::Word || t.techy {
                continue;
            }
            // The possessive ending is not part of the word.
            let core = t
                .text
                .strip_suffix("'s")
                .or_else(|| t.text.strip_suffix("s'").map(|s| &t.text[..s.len() + 1]))
                .unwrap_or(&t.text);
            let n = core.chars().count();
            let span = Span::new(t.start, t.start + n);
            let lower = core.to_lowercase();
            if t.text == "u" && t.spaced && c.next(i).is_some() {
                c.push(
                    "spelling",
                    span,
                    LintKind::Spelling,
                    "\"u\" is text-message spelling for \"you\".".into(),
                    vec![Suggestion::ReplaceWith(chars("you"))],
                );
            }
            if n < 2 {
                continue;
            }
            // "mama`s": a backtick typed for an apostrophe.
            if t.text.contains(['`', '´']) {
                c.push(
                    "contraction",
                    Span::new(t.start, t.end),
                    LintKind::Punctuation,
                    "Use an apostrophe, not a backtick or an accent.".into(),
                    vec![Suggestion::ReplaceWith(chars(
                        &t.text.replace(['`', '´'], "'"),
                    ))],
                );
                continue;
            }
            if let Some((_, to)) = CONTRACTIONS.iter().find(|(from, _)| *from == lower)
                && core == t.text
                && t.text != "IM"
            {
                let fix = if to.starts_with('I') {
                    Suggestion::ReplaceWith(chars(to))
                } else {
                    replace(t, to)
                };
                c.push(
                    "contraction",
                    span,
                    LintKind::Punctuation,
                    format!("The contraction is written \"{to}\"."),
                    vec![fix],
                );
                continue;
            }
            let mut rest = core.chars();
            let first = rest.next().unwrap_or(' ');
            let capital = first.is_uppercase();
            let caps_inside = rest.clone().any(char::is_uppercase);
            let all_caps = capital && rest.all(|c| !c.is_lowercase());
            // "McDonalds", "Barrys Auto": a name the list has, without its apostrophe.
            if capital
                && !all_caps
                && core == t.text
                && lex.find(core).is_none()
                && let Some(owner) = core.strip_suffix('s')
            {
                let owned = format!("{owner}'s");
                // Not "the Kennedys", and not a surname after a first name ("Warren Jeffs").
                let before_noun = c.next(i).is_some_and(|x| {
                    let f = c.lex.flags(&x.lower);
                    f & NOUN != 0 && f & (VERB | lexicon::OTHER) == 0
                }) && !c.prev(i).is_some_and(|p| {
                    p.one_of(&["the", "these", "those", "all"])
                        || p.text.chars().next().is_some_and(char::is_uppercase) && !p.starts
                });
                let name = lex.find(owner).filter(|e| {
                    e.rank <= 7
                        && e.is(NOUN)
                        && lex.get(&owner.to_lowercase()).is_none()
                        && owner.chars().count() >= 4
                });
                if lex.find(&owned).is_some() || name.is_some() && before_noun {
                    c.push(
                        "contraction",
                        span,
                        LintKind::Punctuation,
                        format!("\"{owned}\" is written with an apostrophe."),
                        vec![Suggestion::ReplaceWith(chars(&owned))],
                    );
                    continue;
                }
                // "the Kennedys": a family.
                if name.is_some() {
                    continue;
                }
            }
            // "iPhone", "PowerPoint"; a "Mc" name can still be misspelled ("McDonals").
            if caps_inside && !all_caps && !(core.starts_with("Mc") && lex.find(core).is_none()) {
                continue;
            }
            let hyphenated = (!t.spaced && i > 0 && c.toks[i - 1].punct('-'))
                || c.toks.get(i + 1).is_some_and(|x| !x.spaced && x.punct('-'));
            let mut known = lex.find(core);
            if known.is_none() && c.toks.get(i + 1).is_some_and(|x| !x.spaced && x.punct('.')) {
                known = lex.find(&format!("{core}."));
            }
            if known.is_none() && core.contains('\'') {
                // "teacher's" was handled above; this is "o'clock", "rock'n'roll", or a
                // contraction with a slip in it ("doens't").
                let to = NEGATIONS.iter().find(|to| {
                    lower.ends_with('t')
                        && lower.is_ascii()
                        && spell::distance(lower.as_bytes(), to.as_bytes(), 1).is_some()
                });
                if let Some(to) = to {
                    c.push(
                        "spelling",
                        span,
                        LintKind::Spelling,
                        format!("\"{core}\" is not in the dictionary."),
                        vec![replace(t, to)],
                    );
                }
                continue;
            }
            if let Some(e) = known {
                // "english" is a rare word of its own and nearly always the language.
                let name = first.to_uppercase().collect::<String>() + &lower[first.len_utf8()..];
                if !capital && e.rank >= 8 && lex.get(&name).is_some_and(|n| n.rank <= 6) {
                    c.push(
                        "capitalization",
                        span,
                        LintKind::Capitalization,
                        format!("\"{name}\" is written with a capital letter."),
                        vec![Suggestion::ReplaceWith(chars(&name))],
                    );
                } else if e.regions & self.regions == 0 {
                    let to = spell::candidates(lex, &lower, self.regions, capital)
                        .into_iter()
                        .find(|c| c.distance <= 2)
                        .map(|c| c.word);
                    let fix = to.iter().map(|to| replace(t, to)).collect();
                    c.push(
                        "dialect",
                        span,
                        LintKind::Regionalism,
                        format!("\"{core}\" is the spelling of another variety of English."),
                        fix,
                    );
                }
                continue;
            }
            // An acronym, unless the words around it are in capitals too.
            let shouted = |k: usize| {
                c.toks.get(k).is_some_and(|x| {
                    x.kind == Kind::Word
                        && x.text.chars().count() >= 2
                        && x.all_caps()
                        && lex.find(&x.text).is_some()
                })
            };
            if all_caps && !(n >= 4 && (shouted(i + 1) || i > 0 && shouted(i - 1))) {
                continue;
            }
            let capital = capital && !all_caps;
            // "sooo", "waaay": drawn out on purpose.
            if stretched(&lower, lex) {
                continue;
            }
            let found = spell::candidates(lex, &lower, self.regions, capital);
            let near = found.iter().any(|f| f.distance == 1 && f.rank <= 2);
            if let Some(name) = found.first().filter(|f| f.distance == 0) {
                // "url" is "URL", but "amd" is more likely "and", and "al-" a prefix.
                let initialism = name.word.chars().all(|c| !c.is_lowercase());
                if !capital && !hyphenated && !(initialism && (near || n < 3)) {
                    c.push(
                        "capitalization",
                        span,
                        LintKind::Capitalization,
                        format!("\"{}\" is written with a capital letter.", name.word),
                        vec![Suggestion::ReplaceWith(chars(&name.word))],
                    );
                    continue;
                }
                if !near {
                    continue;
                }
            }
            let found: Vec<_> = found.into_iter().filter(|f| f.distance > 0).collect();
            // Two letters are a code or an abbreviation ("vi", "kg").
            if n == 2 && !found.first().is_some_and(|f| f.certain()) {
                continue;
            }
            // A capitalized or hyphenated unknown word is most often a name or a coinage: it is
            // a misspelling only when a common word is one slip away, or two that sound the
            // same. Next to another capitalized word it is part of a name.
            let certain = found.first().is_some_and(|f| f.certain());
            let top = || found.iter().take(3);
            let to_name = found.first().is_some_and(|f| {
                f.word.chars().next().is_some_and(char::is_uppercase)
                    && f.distance == 1
                    && (n >= 6 || n == 5 && f.rank <= 7)
            });
            let close = to_name
                || top().any(|f| {
                    f.rank <= 6
                        && (f.distance == 1 && n >= 6 || f.distance == 2 && f.alike && n >= 8)
                        || f.rank <= 4 && f.distance == 1 && n == 5
                        // A long word two slips from a common one is rarely a name.
                        || f.rank <= 4 && f.distance == 2 && n >= 10
                });
            // A neighbour that is a name itself: capitalized and not a common word.
            let name_at = |k: usize| {
                c.toks.get(k).is_some_and(|x| {
                    x.kind == Kind::Word
                        && !x.starts
                        && x.text.chars().next().is_some_and(char::is_uppercase)
                        && lex.get(&x.lower).is_none()
                })
            };
            let in_name = capital && (name_at(i + 1) || i > 0 && !t.starts && name_at(i - 1));
            // The first word of a sentence has a capital whatever it is.
            let opens = capital
                && t.starts
                && c.next(i).is_some_and(|x| x.lowercase() || x.text == "I")
                && top().any(|f| {
                    f.rank <= 6
                        && (f.distance == 1 && n >= 4 || f.distance == 2 && f.alike && n >= 6)
                });
            if (capital || hyphenated) && !certain && !opens && (!close || in_name && !to_name) {
                continue;
            }
            let fix = found
                .iter()
                .take(3)
                .map(|f| {
                    if f.word.chars().next().is_some_and(char::is_uppercase) {
                        Suggestion::ReplaceWith(chars(&f.word))
                    } else {
                        Suggestion::replace_with_match_case(chars(&f.word), &chars(core))
                    }
                })
                .collect();
            c.push(
                "spelling",
                span,
                LintKind::Spelling,
                format!("\"{core}\" is not in the dictionary."),
                fix,
            );
        }
    }
}

fn capitalization(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        let t = &c.toks[i];
        if t.kind != Kind::Word || t.techy {
            continue;
        }
        let glued_after = c.toks.get(i + 1).is_some_and(|x| {
            !x.spaced && x.kind == Kind::Punct && !",;!?".contains(x.text.as_str())
        });
        let glued_before = !t.spaced && i > 0;
        if (t.text == "i" || t.text.starts_with("i'"))
            && !glued_before
            && !(t.text == "i" && glued_after)
        {
            let to = format!("I{}", &t.text[1..]);
            c.push(
                "capitalization",
                Span::new(t.start, t.end),
                LintKind::Capitalization,
                "The pronoun \"I\" is always a capital letter.".into(),
                vec![Suggestion::ReplaceWith(chars(&to))],
            );
            continue;
        }
        if !t.starts || !t.lowercase() || glued_before || t.text.chars().count() < 2 {
            continue;
        }
        if c.lex.get(&t.lower).is_none() {
            continue;
        }
        // A line that does not follow a full stop is a sentence only if it reads like one.
        if !t.after_stop {
            // After a code block or a list, a paragraph often goes on in mid-sentence.
            if i > 0
                && t.one_of(&[
                    "and", "or", "but", "so", "because", "which", "that", "to", "of", "in", "for",
                    "with", "then", "where", "when", "if", "as", "by", "on", "at", "from",
                ])
            {
                continue;
            }
            let end = (i + 1..c.toks.len())
                .find(|k| c.toks[*k].starts)
                .unwrap_or(c.toks.len());
            let words = c.toks[i..end]
                .iter()
                .filter(|t| t.kind == Kind::Word)
                .count();
            let stopped = c.toks[i..end]
                .iter()
                .rev()
                .find(|t| !"\"')]".contains(t.text.as_str()))
                .is_some_and(|t| t.punct('.') || t.punct('!') || t.punct('?'));
            if words < 4 || !stopped {
                continue;
            }
        }
        let mut to = chars(&t.text);
        to[0] = to[0].to_uppercase().next().unwrap_or(to[0]);
        c.push(
            "sentence_capitalization",
            Span::new(t.start, t.end),
            LintKind::Capitalization,
            "A sentence starts with a capital letter.".into(),
            vec![Suggestion::ReplaceWith(to)],
        );
    }
}

const REPEATABLE: &[&str] = &[
    "had", "that", "is", "so", "much", "many", "far", "no", "bye", "ha", "blah", "yeah", "ok",
    "la", "na", "hey", "now", "well", "please", "yes", "wait", "go", "more", "never", "again",
    "long", "big", "too", "oh", "ah", "ho", "knock", "wow", "hip", "yum", "boo", "tut", "cha",
    "bla", "sir",
];

fn repeated(c: &mut Ctx) {
    for i in 1..c.toks.len() {
        let (a, b) = (&c.toks[i - 1], &c.toks[i]);
        if a.kind != Kind::Word
            || b.kind != Kind::Word
            || a.techy
            || b.techy
            || !b.spaced
            || b.breaks > 0
        {
            continue;
        }
        if a.lower != b.lower
            || a.lower.chars().count() < 2
            || REPEATABLE.contains(&a.lower.as_str())
        {
            continue;
        }
        // "Bora Bora", "Walla Walla".
        if b.text.chars().next().is_some_and(char::is_uppercase)
            && !b.starts
            && c.lex.get(&b.lower).is_none()
        {
            continue;
        }
        c.push(
            "repeated_word",
            Span::new(a.start, b.end),
            LintKind::Repetition,
            format!("\"{}\" is written twice.", a.text),
            vec![Suggestion::ReplaceWith(chars(&a.text))],
        );
    }
}

fn articles(c: &mut Ctx) {
    for i in 0..c.toks.len().saturating_sub(1) {
        let (a, b) = (&c.toks[i], &c.toks[i + 1]);
        if !(a.is("a") || a.is("an")) || a.techy || !b.spaced || b.breaks > 0 || b.starts {
            continue;
        }
        if !a.spaced && i > 0 || a.text == "A" && !a.starts || a.text == "AN" {
            continue;
        }
        let Some(an) = takes_an(b) else { continue };
        if an == (a.lower == "an") {
            continue;
        }
        let to = if an { "an" } else { "a" };
        let sound = if an { "a vowel" } else { "a consonant" };
        let message = format!("\"{}\" begins with {sound} sound: use \"{to}\".", b.text);
        c.flag("a_an", i, LintKind::Grammar, message, Some(to.into()));
    }
}

/// Adjective and noun used together without an article, as a name for a kind of thing.
const FIXED_PAIRS: &[(&str, &str)] = &[
    ("open", "source"),
    ("closed", "source"),
    ("free", "software"),
    ("public", "domain"),
    ("real", "time"),
    ("full", "time"),
    ("part", "time"),
    ("high", "quality"),
    ("low", "cost"),
    ("good", "value"),
    ("common", "sense"),
    ("first", "class"),
    ("top", "priority"),
    ("high", "priority"),
    ("low", "priority"),
    ("second", "nature"),
];

/// Words between an article and its noun that are not what the article is missing from.
const NOT_DESCRIBING: &[&str] = &[
    "such", "many", "few", "several", "other", "another", "same", "own", "next", "last", "each",
    "every", "both", "all", "any", "some", "more", "most", "less", "much", "enough", "half",
    "first", "second", "third", "only", "what", "which", "whose", "either", "neither", "little",
];
const BEFORE_BARE_NOUN: &[&str] = &[
    "is", "was", "be", "been", "are", "were", "am", "'s", "become", "becomes", "became", "have",
    "has", "had", "having", "got", "get", "gets", "need", "needs", "needed", "want", "wants",
    "wanted", "make", "makes", "made", "give", "gives", "gave", "bring", "brings", "brought",
    "find", "found", "buy", "bought", "without", "into",
];

/// Set phrases written without their article.
const ARTICLE_PHRASES: &[(&str, &str)] = &[
    ("on other hand", "on the other hand"),
    ("in other hand", "on the other hand"),
    ("on the another hand", "on the other hand"),
    ("for long time", "for a long time"),
    ("take long time", "take a long time"),
    ("takes long time", "takes a long time"),
    ("took long time", "took a long time"),
    ("on internet", "on the internet"),
    ("in internet", "on the internet"),
    ("all over world", "all over the world"),
    ("around world", "around the world"),
    ("in whole world", "in the whole world"),
    ("as result", "as a result"),
    ("as result of", "as a result of"),
    ("in long run", "in the long run"),
    ("for first time", "for the first time"),
    ("at first time", "for the first time"),
    ("on other side", "on the other side"),
    ("in united states", "in the United States"),
    ("of united states", "of the United States"),
    ("to united states", "to the United States"),
    ("in usa", "in the USA"),
    ("in uk", "in the UK"),
    ("play important role", "play an important role"),
    ("plays important role", "plays an important role"),
    ("played important role", "played an important role"),
    ("have good time", "have a good time"),
    ("had good time", "had a good time"),
    ("in hurry", "in a hurry"),
    ("as matter of fact", "as a matter of fact"),
    ("at end of", "at the end of"),
    ("at beginning of", "at the beginning of"),
    ("in beginning of", "at the beginning of"),
    ("in middle of", "in the middle of"),
    ("at moment", "at the moment"),
    ("in morning", "in the morning"),
    ("in afternoon", "in the afternoon"),
    ("in evening", "in the evening"),
    ("one of most", "one of the most"),
    ("one of best", "one of the best"),
    ("is best way", "is the best way"),
    ("in case of the", "in the case of the"),
    ("most of people", "most people"),
    ("lot of", "a lot of"),
    ("few years ago", "a few years ago"),
    ("few days ago", "a few days ago"),
    ("in my point of view", "from my point of view"),
];
const DETERMINERS: &[&str] = &[
    "this", "these", "those", "my", "your", "his", "our", "their", "a", "an",
];

/// "It will be good situation", "For the these reasons".
fn missing_articles(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        if c.word(i).is_none() {
            continue;
        }
        for (wrong, right) in ARTICLE_PHRASES {
            let words: Vec<&str> = wrong.split(' ').collect();
            let fits = words.iter().enumerate().all(|(k, w)| {
                c.word(i + k)
                    .is_some_and(|t| t.lower == *w && (k == 0 || t.spaced && !t.starts))
            });
            // "a lot of", "the last few years ago".
            let led = c.prev(i).is_some_and(|p| {
                p.one_of(&[
                    "a", "the", "an", "whole", "that", "this", "last", "past", "next",
                ]) || c.flags(p) & ADJ != 0
            });
            let preposition =
                ["in", "on", "at", "for", "as", "of", "to", "all"].contains(&words[0]);
            if !fits || led && !preposition {
                continue;
            }
            let last = i + words.len() - 1;
            let span = Span::new(c.toks[i].start, c.toks[last].end);
            let fix = Suggestion::replace_with_match_case(chars(right), &chars(&c.toks[i].text));
            c.push(
                "article",
                span,
                LintKind::Grammar,
                format!("The phrase is \"{right}\"."),
                vec![fix],
            );
            break;
        }
        // "the these reasons", "a my friend".
        let t = &c.toks[i];
        if t.one_of(&["the", "a", "an"])
            && !t.techy
            && (t.lowercase() || t.starts)
            && let Some(n) = c.next(i)
            && n.one_of(DETERMINERS)
            && n.lowercase()
            && !(t.is("the") && n.one_of(&["a", "an"]))
            && !(n.one_of(&["a", "an"]) && t.one_of(&["a", "an"]))
            && c.next(i + 1).is_some()
        {
            c.push(
                "article",
                Span::new(t.start, n.end),
                LintKind::Grammar,
                format!("\"{}\" and \"{}\" do not go together.", t.text, n.text),
                vec![Suggestion::replace_with_match_case(
                    chars(&n.text),
                    &chars(&t.text),
                )],
            );
        }
        // "is not same": "the same".
        if t.is("same")
            && t.lowercase()
            && !c.toks.get(i + 1).is_some_and(|n| !n.spaced && n.punct('-'))
            && let Some(p) = c.prev(i)
            && !p.one_of(&[
                "the", "this", "that", "these", "those", "very", "exact", "my", "your", "his",
                "her", "its", "our", "their", "all", "and", "or",
            ])
            && c.flags(p) & ADJ == 0
            && p.kind == Kind::Word
        {
            c.flag(
                "article",
                i,
                LintKind::Grammar,
                "\"same\" goes with \"the\".".into(),
                Some("the same".into()),
            );
        }
    }
    for i in 2..c.toks.len() {
        let noun = &c.toks[i];
        if noun.kind != Kind::Word
            || noun.techy
            || !noun.lowercase()
            || noun.starts
            || !noun.spaced
            || c.lex.flags(&noun.lower) & lexicon::COUNT == 0
            || c.lex.flags(&noun.lower) & ADJ != 0
            || c.toks.get(i + 1).is_some_and(|n| n.kind == Kind::Number)
            || FUNCTION_WORDS.contains(&noun.lower.as_str())
        {
            continue;
        }
        // "job market", "idea of": the noun must close its phrase.
        if let Some(n) = c.toks.get(i + 1)
            && n.kind == Kind::Word
            && !n.starts
            && c.flags(n) & (NOUN | PLURAL | GERUND) != 0
        {
            continue;
        }
        let describes = |t: &Tok| {
            t.kind == Kind::Word
                && !t.techy
                && t.spaced
                && !t.starts
                && t.lowercase()
                && c.flags(t) & ADJ != 0
                && c.flags(t) & (lexicon::OTHER | PLURAL | PAST | PARTICIPLE) == 0
                && !t.one_of(NOT_DESCRIBING)
                && !t.one_of(NUMBERS)
        };
        if !describes(&c.toks[i - 1])
            || FIXED_PAIRS.contains(&(c.toks[i - 1].lower.as_str(), noun.lower.as_str()))
        {
            continue;
        }
        let mut first = i - 1;
        if first >= 2 && c.toks[first - 1].one_of(&["very", "really", "quite"]) {
            first -= 1;
        }
        let before = &c.toks[first - 1];
        if !before.one_of(BEFORE_BARE_NOUN) || !c.toks[first].spaced || c.toks[first].starts {
            continue;
        }
        let head = &c.toks[first];
        let Some(an) = takes_an(head) else { continue };
        let a = if an { "an" } else { "a" };
        c.push(
            "article",
            Span::new(head.start, head.end),
            LintKind::Grammar,
            format!(
                "\"{}\" takes an article here: \"{a} {} … {}\".",
                noun.text, head.text, noun.text
            ),
            vec![Suggestion::ReplaceWith(chars(&format!(
                "{a} {}",
                head.text
            )))],
        );
    }
}

fn agreement(c: &mut Ctx) {
    let lex = c.lex;
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let Some(v) = c.next(i) else { continue };
        let f = c.flags(v);
        let subject = t.lower.as_str();
        let verb = v.lower.as_str();
        let message = |to: &str| {
            format!(
                "\"{}\" does not agree with \"{}\": use \"{to}\".",
                v.text, t.text
            )
        };
        // "Does he go", "I suggest he go": the base form is right.
        let inverted =
            c.before(i, 3, &[DO, DO_NOT, MODALS, &["to"]]) || c.before(i, 6, &[SUBJUNCTIVE]);
        let to: Option<String> = match subject {
            "he" | "she" | "it" => {
                // "She sort of agreed", "he cross examined": not the verb of the clause.
                let aside = f & NOUN != 0
                    && c.next(i + 1).is_some_and(|x| {
                        x.is("of")
                            || c.lex.flags(&x.lower) & (VERB | PAST) != 0
                                && !x.one_of(FUNCTION_WORDS)
                    });
                let subject_position = !aside && subject != "it"
                    || !aside && t.starts
                    || c.prev(i).is_some_and(|p| p.one_of(CLAUSE_OPENERS))
                    || i > 0 && c.toks[i - 1].punct(',');
                if !subject_position || inverted {
                    None
                } else {
                    match verb {
                        "are" => Some("is".into()),
                        "have" => Some("has".into()),
                        "do" => Some("does".into()),
                        "don't" => Some("doesn't".into()),
                        "aren't" => Some("isn't".into()),
                        "haven't" => Some("hasn't".into()),
                        "am" => Some("is".into()),
                        _ if f & VERB != 0
                            && f & (THIRD | PAST | ADVERB | lexicon::OTHER) == 0
                            && !MODALS.contains(&verb) =>
                        {
                            lex.third(verb)
                        }
                        _ => None,
                    }
                }
            }
            "i" if t.text == "I"
                && (t.starts
                    || c.prev(i).is_some_and(Tok::lowercase)
                    || i > 0 && c.toks[i - 1].punct(',')) =>
            {
                match verb {
                    "is" | "are" if !c.prev(i).is_some_and(|p| p.one_of(&["and", "or", "nor"])) => {
                        Some("am".into())
                    }
                    "has" => Some("have".into()),
                    "does" => Some("do".into()),
                    "doesn't" => Some("don't".into()),
                    "isn't" | "aren't" => Some("am not".into()),
                    _ if f & THIRD != 0 && f & (VERB | PAST | NOUN | ADJ | ADVERB) == 0 => {
                        lex.verb_of_third(verb)
                    }
                    _ => None,
                }
            }
            "you"
                if !(t.starts
                    || c.prev(i).is_some_and(|p| p.one_of(CLAUSE_OPENERS))
                    || i > 0 && c.toks[i - 1].punct(',')) =>
            {
                None
            }
            "we" | "they" | "you" => match verb {
                "is" => Some("are".into()),
                "was" => Some("were".into()),
                "has" => Some("have".into()),
                "does" => Some("do".into()),
                "doesn't" => Some("don't".into()),
                "isn't" => Some("aren't".into()),
                "wasn't" => Some("weren't".into()),
                "hasn't" => Some("haven't".into()),
                _ if subject != "you" && f & THIRD != 0 && f & (VERB | PAST | NOUN) == 0 => {
                    lex.verb_of_third(verb)
                }
                _ => None,
            },
            "everyone" | "everybody" | "someone" | "somebody" | "nobody" if !inverted => match verb
            {
                "are" => Some("is".into()),
                "were" => Some("was".into()),
                "have" => Some("has".into()),
                "don't" => Some("doesn't".into()),
                _ => None,
            },
            _ => None,
        };
        if let Some(to) = to {
            let m = message(&to);
            c.flag("agreement", i + 1, LintKind::Agreement, m, Some(to));
        }
    }
    // A noun phrase that opens the sentence, and the verb right after it.
    for i in 0..c.toks.len() {
        if !c.toks[i].starts || c.toks[i].kind != Kind::Word {
            continue;
        }
        let singular_det = [
            "the", "a", "an", "this", "that", "my", "your", "his", "her", "our", "their", "every",
            "each",
        ];
        let plural_det = [
            "the", "these", "those", "my", "your", "his", "her", "our", "their", "some", "many",
            "all", "most", "both", "several",
        ];
        let det = &c.toks[i];
        if !det.one_of(&singular_det) && !det.one_of(&plural_det) {
            continue;
        }
        let mut k = i + 1;
        // At most one adjective.
        if let (Some(a), Some(_)) = (c.next(i), c.next(i + 1))
            && c.flags(a) & ADJ != 0
            && c.flags(a) & (NOUN | PLURAL | VERB) == 0
        {
            k += 1;
        }
        let (Some(head), Some(v)) = (c.next(k - 1), c.next(k)) else {
            continue;
        };
        if !head.lowercase() || COLLECTIVE.contains(&head.lower.as_str()) {
            continue;
        }
        let f = c.flags(head);
        let plural = f & PLURAL != 0 && f & NOUN == 0
            || matches!(head.lower.as_str(), "children" | "men" | "women");
        let singular = f & NOUN != 0
            && f & (PLURAL | ADJ | ADVERB | lexicon::OTHER) == 0
            && lex.plural(&head.lower).is_some();
        let to = if plural && det.one_of(&plural_det) {
            match v.lower.as_str() {
                "is" => Some("are"),
                "was" => Some("were"),
                "has" => Some("have"),
                "does" => Some("do"),
                "doesn't" => Some("don't"),
                "isn't" => Some("aren't"),
                _ => None,
            }
        } else if singular && det.one_of(&singular_det) {
            match v.lower.as_str() {
                "are" => Some("is"),
                "were" => Some("was"),
                "have" => Some("has"),
                "don't" => Some("doesn't"),
                "aren't" => Some("isn't"),
                _ => None,
            }
        } else {
            None
        };
        if let Some(to) = to {
            let m = format!(
                "\"{}\" does not agree with \"{}\": use \"{to}\".",
                v.text, head.text
            );
            c.flag("agreement", k + 1, LintKind::Agreement, m, Some(to.into()));
        }
    }
}

fn verb_forms(c: &mut Ctx) {
    let lex = c.lex;
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let lead = t.lower.as_str();
        let noun_use = c.prev(i).is_some_and(|p| {
            p.one_of(&[
                "a", "the", "my", "his", "her", "their", "this", "that", "free", "good", "strong",
                "last", "tin", "trash", "garbage",
            ])
        });
        if MODALS.contains(&lead) && !noun_use && !(lead == "may" && t.text == "May" && !t.starts) {
            let Some(k) = c.after_adverbs(i) else {
                continue;
            };
            let v = &c.toks[k];
            let f = c.flags(v);
            // "it will causes heat": after its subject a modal is followed by a verb, so a
            // word that is a plural as well is the verb. Not in a question ("will prices rise").
            let stated =
                c.prev(i).is_some_and(|p| {
                    !p.one_of(&[
                        "so", "nor", "neither", "as", "than", "only", "never", "rarely", "how",
                        "what", "why", "when", "where", "which", "who", "whom", "whose", "and",
                        "or", "but", "then", "that", "if", "whether",
                    ]) && (p.one_of(SUBJECTS) || c.flags(p) & (NOUN | PLURAL) != 0)
                }) && !matches!(lead, "can" | "may" | "might" | "should" | "need" | "dare");
            let wrong = f & VERB == 0
                && (f & THIRD != 0
                    && (f & (NOUN | PLURAL | ADJ | ADVERB) == 0
                        || stated && f & (NOUN | ADJ | ADVERB) == 0 && k == i + 1)
                    // An adjective would need "be" as well: "could lost" is wrong either way.
                    || f & (PAST | PARTICIPLE) != 0 && f & ADVERB == 0);
            if wrong
                && let Some(base) = lex
                    .verb_of_third(&v.lower)
                    .filter(|_| f & THIRD != 0)
                    .or_else(|| lex.verb_of_past(&v.lower))
            {
                let m = format!("The base form follows \"{}\": use \"{base}\".", t.text);
                c.flag("verb_form", k, LintKind::Grammar, m, Some(base));
            }
            continue;
        }
        let negated_do =
            DO_NOT.contains(&lead) || DO.contains(&lead) && c.next(i).is_some_and(|n| n.is("not"));
        let question = DO.contains(&lead)
            && c.next(i)
                .is_some_and(|n| n.one_of(&["he", "she", "it", "they", "we", "you", "i"]));
        if negated_do || question {
            let from = if DO_NOT.contains(&lead) { i } else { i + 1 };
            let Some(k) = c.after_adverbs(from) else {
                continue;
            };
            let v = &c.toks[k];
            let f = c.flags(v);
            let third = f & THIRD != 0 && f & VERB == 0 && (negated_do || f & PLURAL == 0);
            let past = f & PAST != 0
                && (f & VERB == 0 || PAST_HOMOGRAPHS.contains(&v.lower.as_str()))
                && f & (NOUN | PLURAL) == 0
                || PAST_HOMOGRAPHS.contains(&v.lower.as_str()) && negated_do;
            if (third || past)
                && let Some(base) = lex
                    .verb_of_third(&v.lower)
                    .filter(|_| third)
                    .or_else(|| lex.verb_of_past(&v.lower))
                && base != v.lower
            {
                let m = format!("The base form follows \"{}\": use \"{base}\".", t.text);
                c.flag("verb_form", k, LintKind::Grammar, m, Some(base));
            }
            continue;
        }
        if HAVE.contains(&lead) {
            let Some(k) = c.after_adverbs(i) else {
                continue;
            };
            let v = &c.toks[k];
            let f = c.flags(v);
            if f & PAST != 0
                && f & (PARTICIPLE | ADJ) == 0
                && let Some(to) = lex.participle_of_past(&v.lower)
                && !c.starts_noun_phrase(k + 1)
            {
                let m = format!("The past participle follows \"{}\": use \"{to}\".", t.text);
                c.flag("verb_form", k, LintKind::Grammar, m, Some(to.into()));
            }
            continue;
        }
        if matches!(
            lead,
            "be" | "been" | "being" | "is" | "are" | "was" | "were"
        ) && let Some(v) = c.next(i)
            && c.flags(v) & PAST != 0
            && c.flags(v) & (PARTICIPLE | ADJ | NOUN | VERB) == 0
            && let Some(to) = lex.participle_of_past(&v.lower)
        {
            let m = format!("The past participle follows \"{}\": use \"{to}\".", t.text);
            c.flag("verb_form", i + 1, LintKind::Grammar, m, Some(to.into()));
            continue;
        }
        if BE.contains(&lead) {
            let Some(k) = c.after_adverbs(i) else {
                continue;
            };
            let v = &c.toks[k];
            if NOT_AFTER_BE.contains(&v.lower.as_str())
                && !c.before(i, 5, &[DO, &["to", "done", "doing"]])
            {
                let m = format!(
                    "\"{}\" is a verb here and takes no \"{}\" before it.",
                    v.text, t.text
                );
                let fix = if lead.contains('\'') || k != i + 1 {
                    Vec::new()
                } else {
                    vec![Suggestion::ReplaceWith(chars(&v.text))]
                };
                c.push(
                    "verb_form",
                    Span::new(t.start, v.end),
                    LintKind::Grammar,
                    m,
                    fix,
                );
            }
            continue;
        }
        if lead == "to" {
            let Some(v) = c.next(i) else { continue };
            let f = c.flags(v);
            let wants_verb = c.prev(i).is_some_and(|p| {
                p.one_of(&[
                    "want",
                    "wants",
                    "wanted",
                    "need",
                    "needs",
                    "needed",
                    "try",
                    "tries",
                    "tried",
                    "like",
                    "likes",
                    "going",
                    "have",
                    "has",
                    "had",
                    "able",
                    "decide",
                    "decided",
                    "hope",
                    "plan",
                    "how",
                    "order",
                    "begin",
                    "began",
                    "start",
                    "started",
                    "learn",
                    "learned",
                    "not",
                    "easy",
                    "hard",
                    "difficult",
                    "possible",
                    "way",
                    "time",
                ])
            });
            let irregular_past =
                f & PAST != 0 && f & (VERB | PARTICIPLE | NOUN | PLURAL | ADJ | ADVERB) == 0;
            let third = f & THIRD != 0
                && f & (VERB | NOUN | ADJ | ADVERB) == 0
                && (f & PLURAL == 0 || matches!(v.lower.as_str(), "goes" | "does"));
            // "refused to recognized the ceasefire": an object follows, so it is a verb.
            let object = c.next(i + 1).is_some_and(|o| {
                o.one_of(&[
                    "the", "a", "an", "my", "your", "his", "her", "their", "our", "it", "them",
                    "him", "me", "us", "this", "these", "those",
                ])
            });
            let regular_past = f & PAST != 0
                && f & (VERB | NOUN | PLURAL | ADVERB) == 0
                && (wants_verb
                    || object
                        && c.prev(i)
                            .is_some_and(|p| c.lex.flags(&p.lower) & (VERB | PAST | THIRD) != 0));
            if (irregular_past || third || regular_past)
                && let Some(base) = lex
                    .verb_of_third(&v.lower)
                    .filter(|_| third)
                    .or_else(|| lex.verb_of_past(&v.lower))
                && base != v.lower
            {
                let m = format!("The base form follows \"to\": use \"{base}\".");
                c.flag("verb_form", i + 1, LintKind::Grammar, m, Some(base));
            }
        }
    }
}

fn noun_number(c: &mut Ctx) {
    let lex = c.lex;
    for i in 0..c.toks.len() {
        let Some(t) = c
            .toks
            .get(i)
            .filter(|t| !t.techy && matches!(t.kind, Kind::Word | Kind::Number))
        else {
            continue;
        };
        let w = t.lower.as_str();
        // A mass noun in the plural.
        if t.kind == Kind::Word
            && let Some(stem) = w.strip_suffix('s')
            && MASS_NOUNS.contains(&stem)
            && !matches!(
                stem,
                "stuff" | "evidence" | "research" | "progress" | "fun" | "luck" | "traffic" | "new"
            )
        {
            let m = format!("\"{stem}\" has no plural.");
            c.flag("noun_number", i, LintKind::Agreement, m, Some(stem.into()));
            continue;
        }
        let Some(n) = c.next(i) else { continue };
        let f = c.flags(n);
        let noun = n.lower.as_str();
        let compound = c.starts_noun_phrase(i + 2)
            || c.toks
                .get(i + 2)
                .is_some_and(|x| !x.spaced && (x.punct('-') || x.punct('\'')));
        if n.text.contains('\'') || !n.lowercase() {
            continue;
        }
        // "all three report", "these run nightly": a word that is a verb as well is the noun
        // only where the phrase clearly ends.
        let ends = c.toks.get(i + 2).is_none_or(|x| {
            x.starts
                || x.kind == Kind::Punct
                || x.one_of(&[
                    "of", "why", "that", "for", "in", "on", "is", "are", "was", "were", "which",
                    "who",
                ])
        });
        let many = (f & VERB == 0 || ends)
            && t.kind == Kind::Word
            && (matches!(
                w,
                "many" | "several" | "various" | "numerous" | "these" | "those"
            ) || NUMBERS.contains(&w)
                // "category five storm"
                && !c.prev(i).is_some_and(|p| {
                    p.one_of(&["category", "stage", "level", "phase", "type", "class", "grade", "number", "page", "chapter", "version", "line", "route", "bus", "gate", "room", "step", "part", "section"])
                }))
            // "as many see the problem": a verb, with its object.
            && !(f & VERB != 0
                && c.next(i + 1).is_some_and(|o| {
                    o.one_of(&["the", "a", "an", "this", "that", "these", "those", "it", "them", "him", "her", "us", "me", "my", "your", "his", "their", "our"])
                }));
        // "a lot of scientist", "a couple of day".
        let quantity = w == "of"
            && i >= 1
            && t.spaced
            && ends
            && (c.toks[i - 1].one_of(&[
                "couple",
                "number",
                "dozens",
                "hundreds",
                "thousands",
                "millions",
            ]));
        // "many subject in school": a word that is an adjective as well, where the phrase ends.
        let named = f & ADJ == 0
            || ends
                && !c.toks.get(i + 2).is_some_and(|x| x.punct(','))
                && lex
                    .plural(noun)
                    .is_some_and(|p| lex.get(&p).is_some_and(|e| e.rank <= 6))
                && !matches!(
                    noun,
                    "present"
                        | "public"
                        | "right"
                        | "left"
                        | "kind"
                        | "total"
                        | "final"
                        | "past"
                        | "future"
                        | "current"
                        | "representative"
                        | "individual"
                        | "native"
                        | "relative"
                        | "general"
                        | "local"
                        | "regular"
                        | "initial"
                        | "original"
                        | "potential"
                        | "prior"
                        | "official"
                );
        // "many new employee every year".
        if t.kind == Kind::Word
            && matches!(w, "many" | "several" | "various" | "numerous")
            && f & ADJ != 0
            && f & (PLURAL | lexicon::OTHER | COMPARATIVE) == 0
            && n.lowercase()
            && let Some(h) = c.next(i + 1)
            && h.lowercase()
            && !c
                .next(i + 2)
                .is_some_and(|x| c.flags(x) & (NOUN | PLURAL | GERUND) != 0)
            && !COLLECTIVE.contains(&h.lower.as_str())
            && !MASS_NOUNS.contains(&h.lower.as_str())
        {
            let hf = c.flags(h);
            if hf & NOUN != 0
                && hf & (PLURAL | ADJ | ADVERB | VERB | lexicon::OTHER | lexicon::MASS) == 0
                && let Some(to) = lex.plural(&h.lower)
                && to != h.lower
            {
                let m = format!("A plural noun follows \"{}\": use \"{to}\".", t.text);
                c.flag("noun_number", i + 2, LintKind::Agreement, m, Some(to));
                continue;
            }
        }
        // "a slow movements": look past one adjective.
        if matches!(w, "a" | "an")
            && !(t.text == "A" && !t.starts)
            && f & ADJ != 0
            && f & (PLURAL | lexicon::OTHER | COMPARATIVE) == 0
            && !n.one_of(&[
                "few",
                "many",
                "great",
                "good",
                "further",
                "additional",
                "mere",
                "full",
                "whole",
                "extra",
                "total",
                "record",
                "estimated",
                "more",
                "little",
                "bare",
                "scant",
            ])
            && let Some(h) = c.next(i + 1)
            && h.lowercase()
            && !c.starts_noun_phrase(i + 3)
            && !c.toks.get(i + 3).is_some_and(|x| !x.spaced && x.punct('-'))
        {
            let hf = c.flags(h);
            if hf & PLURAL != 0
                && hf & (NOUN | VERB | THIRD | ADJ | ADVERB) == 0
                && let Some(to) = lex.singular(&h.lower)
            {
                let m = format!("A singular noun follows \"{}\": use \"{to}\".", t.text);
                c.flag("noun_number", i + 2, LintKind::Agreement, m, Some(to));
                continue;
            }
        }
        // "one of the major hospital": look past one adjective.
        if matches!(w, "the" | "my" | "his" | "her" | "our" | "their")
            && i >= 2
            && c.toks[i - 1].is("of")
            && c.toks[i - 2].is("one")
            && f & ADJ != 0
            && f & (PLURAL | SUPERLATIVE) == 0
            && let Some(h) = c.next(i + 1)
            && h.lowercase()
            && !c.starts_noun_phrase(i + 3)
            && !COLLECTIVE.contains(&h.lower.as_str())
            && !MASS_NOUNS.contains(&h.lower.as_str())
        {
            let hf = c.flags(h);
            if hf & NOUN != 0
                && hf & (PLURAL | ADJ | ADVERB | lexicon::OTHER | lexicon::MASS) == 0
                && let Some(to) = lex.plural(&h.lower)
                && to != h.lower
            {
                let m = format!("A plural noun follows \"one of the\": use \"{to}\".");
                c.flag("noun_number", i + 2, LintKind::Agreement, m, Some(to));
                continue;
            }
        }
        let one_of = matches!(
            w,
            "the" | "my" | "his" | "her" | "our" | "their" | "these" | "those"
        ) && i >= 2
            && c.toks[i - 1].is("of")
            && c.toks[i - 2].is("one")
            && c.toks[i].spaced
            && c.toks[i - 1].spaced;
        if (many || one_of || quantity)
            && f & NOUN != 0
            && named
            && f & (PLURAL | ADVERB | lexicon::OTHER | lexicon::MASS) == 0
            && !compound
            && !COLLECTIVE.contains(&noun)
            && !MASS_NOUNS.contains(&noun)
            && !matches!(
                noun,
                "time"
                    | "year"
                    | "day"
                    | "hour"
                    | "minute"
                    | "week"
                    | "month"
                    | "foot"
                    | "inch"
                    | "mile"
                    | "pound"
                    | "dollar"
                    | "euro"
                    | "yen"
                    | "page"
                    | "step"
                    | "star"
                    | "way"
                    | "part"
                    | "piece"
                    | "point"
                    | "second"
                    | "third"
                    | "fold"
                    | "plus"
                    | "more"
                    | "less"
                    | "am"
                    | "pm"
                    | "meter"
                    | "metre"
                    | "gram"
                    | "liter"
                    | "litre"
                    | "byte"
                    | "bit"
                    | "pixel"
                    | "degree"
                    | "man"
                    | "person"
            )
            && let Some(to) = lex.plural(noun)
            && to != noun
        {
            let lead = if one_of {
                "one of the".to_string()
            } else if quantity {
                format!("{} of", c.toks[i - 1].text)
            } else {
                t.text.clone()
            };
            let m = format!("A plural noun follows \"{lead}\": use \"{to}\".");
            c.flag("noun_number", i + 1, LintKind::Agreement, m, Some(to));
            continue;
        }
        let plural_only = f & PLURAL != 0 && f & (NOUN | VERB | THIRD | ADJ | ADVERB) == 0
            || matches!(noun, "people" | "children" | "men" | "women");
        if t.kind != Kind::Word {
            continue;
        }
        if w == "much" && plural_only && !compound {
            let m = format!("\"{}\" can be counted: use \"many\".", n.text);
            c.flag(
                "noun_number",
                i,
                LintKind::Agreement,
                m,
                Some("many".into()),
            );
            continue;
        }
        let one = matches!(w, "a" | "an" | "this" | "every" | "each" | "another")
            && !(t.text == "A" && !t.starts);
        if one
            && plural_only
            && noun != "people"
            && !compound
            && let Some(to) = lex.singular(noun)
        {
            let m = format!("A singular noun follows \"{}\": use \"{to}\".", t.text);
            c.flag("noun_number", i + 1, LintKind::Agreement, m, Some(to));
            continue;
        }
        if matches!(w, "a" | "an")
            && MASS_NOUNS.contains(&noun)
            && !matches!(noun, "research" | "news" | "fun" | "stuff")
            && !compound
        {
            let m = format!("\"{noun}\" cannot be counted and takes no \"{w}\".");
            c.push(
                "noun_number",
                Span::new(t.start, n.end),
                LintKind::Agreement,
                m,
                vec![Suggestion::ReplaceWith(chars(&n.text))],
            );
        }
    }
}

fn comparison(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let Some(n) = c.next(i) else { continue };
        let f = c.flags(n);
        let more = t.is("more")
            && f & COMPARATIVE != 0
            && !matches!(
                n.lower.as_str(),
                "more"
                    | "less"
                    | "later"
                    | "further"
                    | "upper"
                    | "lower"
                    | "elder"
                    | "inner"
                    | "outer"
                    | "former"
                    | "latter"
                    | "fewer"
                    | "other"
                    | "over"
                    | "after"
                    | "rather"
            )
            && !c
                .toks
                .get(i + 2)
                .is_some_and(|x| x.kind == Kind::Word && c.flags(x) & PLURAL != 0);
        let most = t.is("most")
            && f & SUPERLATIVE != 0
            && !matches!(
                n.lower.as_str(),
                "most" | "least" | "first" | "last" | "next"
            );
        if more || most {
            let m = format!("\"{}\" already compares: drop \"{}\".", n.text, t.text);
            c.push(
                "comparison",
                Span::new(t.start, n.end),
                LintKind::Grammar,
                m,
                vec![Suggestion::ReplaceWith(chars(&n.text))],
            );
        }
    }
}

fn confusion(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let Some(n) = c.next(i) else { continue };
        let (w, next) = (t.lower.as_str(), n.lower.as_str());
        let f = c.flags(t);
        let (to, why): (&str, &str) = match (w, next) {
            (
                "its",
                "a" | "an" | "the" | "not" | "been" | "going" | "very" | "also" | "always"
                | "never" | "just" | "really" | "quite" | "already" | "still" | "too",
            ) => (
                "it's",
                "\"it's\" is \"it is\"; \"its\" means belonging to it",
            ),
            ("it's", "own") => (
                "its",
                "\"its\" means belonging to it; \"it's\" is \"it is\"",
            ),
            ("your", "a" | "an" | "the" | "not" | "going" | "gonna" | "very" | "too") => (
                "you're",
                "\"you're\" is \"you are\"; \"your\" means belonging to you",
            ),
            ("their", "is" | "are" | "was" | "were" | "isn't" | "aren't") => {
                ("there", "\"there is\"; \"their\" means belonging to them")
            }
            ("there", "own") => ("their", "\"their\" means belonging to them"),
            _ => ("", ""),
        };
        if !to.is_empty() {
            let m = format!("Use \"{to}\": {why}.");
            c.flag("confusion", i, LintKind::WordChoice, m, Some(to.into()));
            continue;
        }
        // "better then", "more then".
        if next == "then"
            && (matches!(
                w,
                "more" | "less" | "rather" | "other" | "better" | "worse" | "fewer"
            ) || f & COMPARATIVE != 0 && f & (NOUN | VERB | ADVERB) == 0 && w.ends_with("er"))
        {
            let m = "Use \"than\" to compare; \"then\" is about time.".to_string();
            c.flag(
                "confusion",
                i + 1,
                LintKind::WordChoice,
                m,
                Some("than".into()),
            );
            continue;
        }
        // "way to much", "is to big".
        if next == "to"
            && (BE.contains(&w) || matches!(w, "way" | "far" | "be" | "been"))
            && c.next(i + 1).is_some_and(|a| {
                a.one_of(&[
                    "much",
                    "many",
                    "late",
                    "early",
                    "big",
                    "small",
                    "long",
                    "short",
                    "hard",
                    "easy",
                    "fast",
                    "slow",
                    "high",
                    "low",
                    "hot",
                    "cold",
                    "old",
                    "young",
                    "expensive",
                    "difficult",
                    "bad",
                    "few",
                    "often",
                    "soon",
                    "tired",
                    "busy",
                    "heavy",
                    "loud",
                    "quiet",
                    "dark",
                    "large",
                ])
            })
            && !c.starts_noun_phrase(i + 3)
        {
            let m = "Use \"too\" for \"more than enough\".".to_string();
            c.flag(
                "confusion",
                i + 1,
                LintKind::WordChoice,
                m,
                Some("too".into()),
            );
            continue;
        }
        // "to over power", "to out perform".
        if matches!(w, "over" | "out" | "under")
            && c.prev(i).is_some_and(|p| p.is("to") || p.one_of(MODALS))
            && c.lex.flags(next) & VERB != 0
            && !n.one_of(FUNCTION_WORDS)
            && c.lex.flags(&format!("{w}{next}")) & VERB != 0
        {
            let joined = format!("{w}{next}");
            let m = format!("\"{joined}\" is one word.");
            c.push(
                "split_word",
                Span::new(t.start, n.end),
                LintKind::BoundaryError,
                m,
                vec![Suggestion::replace_with_match_case(
                    chars(&joined),
                    &chars(&t.text),
                )],
            );
            continue;
        }
        // "the food was out standing", "in the mean time"
        let fused = match (w, next) {
            ("out", "standing")
                if c.prev(i).is_some_and(|p| {
                    p.one_of(BE) || p.one_of(&["really", "truly", "absolutely", "an", "most"])
                }) =>
            {
                "outstanding"
            }
            ("mean", "time")
                if c.prev(i).is_some_and(|p| p.is("the")) && !c.starts_noun_phrase(i + 2) =>
            {
                "meantime"
            }
            _ => "",
        };
        if !fused.is_empty() {
            let m = format!("\"{fused}\" is one word.");
            c.push(
                "split_word",
                Span::new(t.start, n.end),
                LintKind::BoundaryError,
                m,
                vec![Suggestion::replace_with_match_case(
                    chars(fused),
                    &chars(&t.text),
                )],
            );
            continue;
        }
        // "over paid", "over cooked".
        if w == "over"
            && c.lex.flags(next) & (PAST | PARTICIPLE) != 0
            && c.lex.flags(next) & NOUN == 0
            && c.lex.get(&format!("over{next}")).is_some()
            && !c.prev(i).is_some_and(|p| {
                p.one_of(&[
                    "all", "handed", "taken", "took", "turned", "left", "moved", "came", "went",
                    "is", "was", "be", "been", "it", "them", "him", "her", "us", "me", "you",
                ])
            })
        {
            let joined = format!("over{next}");
            let m = format!("\"{joined}\" is one word.");
            c.push(
                "split_word",
                Span::new(t.start, n.end),
                LintKind::BoundaryError,
                m,
                vec![Suggestion::replace_with_match_case(
                    chars(&joined),
                    &chars(&t.text),
                )],
            );
            continue;
        }
        if let Some((_, _, joined)) = JOIN.iter().find(|(a, b, _)| *a == w && *b == next) {
            // "any more" is two words before a noun ("any more questions"), "some times" in
            // "some times of day".
            let two = match *joined {
                // "day to day", "from day to night".
                "today" | "tonight" => c.prev(i).is_some_and(|p| {
                    p.one_of(&["day", "night", "up", "from", "due", "next", "according"])
                }),
                "sometimes" | "something" | "someone" | "everything" | "anything" => {
                    c.next(i + 1).is_some_and(|x| x.is("of"))
                }
                "itself" | "herself" => c.starts_noun_phrase(i + 2),
                "another" => false,
                "because" | "understand" | "also" | "almost" | "already" | "always"
                | "although" | "tomorrow" | "together" => false,
                _ => c.starts_noun_phrase(i + 2) && c.flags(n) & VERB != 0 && false,
            };
            if !two {
                let m = format!("\"{joined}\" is one word.");
                c.push(
                    "split_word",
                    Span::new(t.start, n.end),
                    LintKind::BoundaryError,
                    m,
                    vec![Suggestion::replace_with_match_case(
                        chars(joined),
                        &chars(&t.text),
                    )],
                );
            }
        }
    }
}

/// An inflected auxiliary where the base form belongs ("can has", "didn't had"), a modal
/// followed by "to", and "there is" before a plural.
fn auxiliaries(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let lead = t.lower.as_str();
        let modal = MODALS.contains(&lead)
            && !c.prev(i).is_some_and(|p| {
                p.one_of(&["a", "the", "my", "his", "her", "their", "this", "that"])
            });
        if modal || DO_NOT.contains(&lead) || lead == "to" {
            let Some(k) = (if lead == "to" {
                c.next(i).map(|_| i + 1)
            } else {
                c.after_adverbs(i)
            }) else {
                continue;
            };
            let v = &c.toks[k];
            let base = match v.lower.as_str() {
                "is" | "are" | "was" | "were" | "am" | "been" if modal => "be",
                "has" | "had" => "have",
                "does" | "did" => "do",
                "to" if modal
                    && k == i + 1
                    // "do whatever it can to help"
                    && !c.before(i, 6, &[&["whatever", "everything", "anything", "all", "what", "best", "as", "effort", "much", "nothing", "something", "whenever", "little", "most"]])
                    && c.next(k).is_some_and(|n| {
                        c.lex.flags(&n.lower) & VERB != 0 || n.one_of(&["do", "have", "be"])
                    }) =>
                {
                    let n = &c.toks[k + 1];
                    let m = format!("The base form follows \"{}\", without \"to\".", t.text);
                    c.push(
                        "verb_form",
                        Span::new(v.start, n.start),
                        LintKind::Grammar,
                        m,
                        vec![Suggestion::Remove],
                    );
                    continue;
                }
                _ => continue,
            };
            // "had to", "to have had", "to do": only a finite form right after is wrong.
            if lead == "to"
                && (v.is("had") && c.prev(i).is_none()
                    || c.prev(i)
                        .is_some_and(|p| p.one_of(&["used", "due", "up", "have", "has", "had"])))
            {
                continue;
            }
            let m = format!("The base form follows \"{}\": use \"{base}\".", t.text);
            c.flag("verb_form", k, LintKind::Grammar, m, Some(base.into()));
            continue;
        }
        if HAVE.contains(&lead)
            && let Some(k) = c.after_adverbs(i)
            && c.toks[k].one_of(&["did", "went"])
            && !c.before(
                i,
                3,
                &[&[
                    "what", "all", "who", "that", "which", "we", "they", "you", "i",
                ]],
            )
        {
            let to = match c.toks[k].lower.as_str() {
                "did" => "done",
                "went" => "gone",
                _ => "been",
            };
            let m = format!("The past participle follows \"{}\": use \"{to}\".", t.text);
            c.flag("verb_form", k, LintKind::Grammar, m, Some(to.into()));
            continue;
        }
        // "There is many reasons."
        if lead == "there"
            && let Some(v) = c.next(i).filter(|v| v.one_of(&["is", "was"]))
            && let Some(n) = c.next(i + 1)
        {
            let f = c.flags(n);
            let plural = f & PLURAL != 0 && f & (NOUN | VERB | ADJ | ADVERB) == 0
                || n.one_of(&[
                    "many", "several", "people", "children", "two", "three", "four", "five",
                    "various", "numerous",
                ]);
            if plural && !(c.starts_noun_phrase(i + 3) && f & PLURAL != 0) {
                let to = if v.lower == "is" { "are" } else { "were" };
                let m = format!("\"{}\" is plural: use \"there {to}\".", n.text);
                c.flag("agreement", i + 1, LintKind::Agreement, m, Some(to.into()));
            }
        }
    }
}

/// Verbs after which "it's" opens a clause ("he said it's fine").
const REPORTING: &[&str] = &[
    "said",
    "says",
    "thinks",
    "thought",
    "knows",
    "knew",
    "believes",
    "believed",
    "means",
    "meant",
    "guessed",
    "hopes",
    "hoped",
    "feels",
    "felt",
    "heard",
    "hears",
    "told",
    "tells",
    "saw",
    "sees",
    "supposed",
    "assumed",
    "assumes",
    "figured",
    "realized",
    "realizes",
    "understood",
    "understands",
    "found",
    "finds",
    "is",
    "was",
    "does",
    "did",
    "has",
    "had",
    "seems",
    "seemed",
    "looks",
    "looked",
    "sounds",
    "sounded",
    "decided",
    "agreed",
    "argued",
    "claimed",
    "claims",
    "noted",
    "notes",
    "shows",
    "showed",
    "suggests",
    "suggested",
    "admitted",
    "explained",
    "explains",
    "wrote",
    "writes",
    "added",
    "replied",
    "answered",
    "mentioned",
    "thats",
    "wishes",
    "wished",
    "bet",
    "swears",
    "swore",
    "learned",
];

fn more_confusion(c: &mut Ctx) {
    const PREPOSITIONS: &[&str] = &[
        "on", "in", "at", "of", "by", "with", "from", "into", "under", "over", "through", "to",
        "about", "despite", "towards", "within", "upon", "onto", "off", "across", "behind", "near",
        "around", "between", "against", "during", "without",
    ];
    // Verbs after which "there" is a place.
    const PLACED: &[&str] = &[
        "went", "gone", "been", "was", "were", "is", "are", "got", "get", "lived", "stayed",
        "arrived", "sat", "stood", "came", "go", "going", "getting", "being", "living", "staying",
        "sitting", "standing", "moving", "moved", "worked", "working", "left", "put", "sent",
        "taken", "took", "brought", "driving", "drove", "flew", "flying", "walked", "walking",
        "found", "saw", "seen", "had", "having", "said", "eaten", "ate", "eating", "shopped",
        "shopping", "visited", "stopped", "played", "playing", "waited", "waiting", "happened",
        "studied", "studying", "born", "made",
    ];
    const LOSE_OBJECTS: &[&str] = &[
        "weight",
        "money",
        "time",
        "control",
        "hope",
        "it",
        "the",
        "my",
        "your",
        "his",
        "her",
        "their",
        "our",
        "a",
        "an",
        "all",
        "everything",
        "some",
        "any",
        "one",
        "them",
        "you",
        "him",
        "me",
        "us",
        "interest",
        "focus",
        "track",
        "touch",
        "faith",
        "sight",
        "patience",
        "data",
        "customers",
    ];
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let w = t.lower.as_str();
        let next = c.next(i);
        let prev = c.prev(i);
        let end = c
            .toks
            .get(i + 1)
            .is_none_or(|x| x.kind == Kind::Punct && ".,!?;".contains(x.text.as_str()));
        let (to, why): (&str, &str) = match w {
            // "Its natural for a child to ask."
            "its"
                if next.is_some_and(|n| {
                    let f = c.flags(n);
                    f & ADJ != 0
                        && f & (NOUN | PLURAL | VERB | GERUND | PARTICIPLE) == 0
                        && n.lower != "own"
                }) && c.next(i + 1).is_some_and(|x| {
                    x.one_of(&["for", "to", "that", "when", "if", "because", "and", "but"])
                }) =>
            {
                (
                    "it's",
                    "\"it's\" is \"it is\"; \"its\" means belonging to it",
                )
            }
            // "on it's side"
            "it's"
                if prev.is_some_and(|p| p.one_of(PREPOSITIONS))
                    && next.is_some_and(|n| {
                        let f = c.flags(n);
                        f & (NOUN | PLURAL) != 0
                            && f & (ADVERB | GERUND | PARTICIPLE | lexicon::OTHER) == 0
                            || f & ADJ != 0
                                && c.next(i + 1)
                                    .is_some_and(|h| c.flags(h) & (NOUN | PLURAL) != 0)
                    }) =>
            {
                (
                    "its",
                    "\"its\" means belonging to it; \"it's\" is \"it is\"",
                )
            }
            // "dragged it's feet": after a verb that takes an object, not one that reports.
            "it's"
                if prev.is_some_and(|p| {
                    let f = c.lex.flags(&p.lower);
                    f & (PAST | THIRD) != 0
                        && f & NOUN == 0
                        && !REPORTING.contains(&p.lower.as_str())
                }) && next.is_some_and(|n| {
                    let f = c.flags(n);
                    (f & (NOUN | PLURAL) != 0
                        && f & (ADVERB | GERUND | PARTICIPLE | lexicon::OTHER) == 0
                        || f & ADJ != 0
                            && f & (ADVERB | GERUND | PARTICIPLE) == 0
                            && c.next(i + 1)
                                .is_some_and(|h| c.flags(h) & (NOUN | PLURAL) != 0))
                        && !n.one_of(&[
                            "time",
                            "fine",
                            "good",
                            "great",
                            "true",
                            "hard",
                            "easy",
                            "possible",
                            "important",
                            "ok",
                            "okay",
                            "nice",
                            "fun",
                            "worth",
                            "best",
                            "better",
                        ])
                }) =>
            {
                (
                    "its",
                    "\"its\" means belonging to it; \"it's\" is \"it is\"",
                )
            }
            // "taking there money", "with there service"
            "there"
                if prev.is_some_and(|p| {
                    let f = c.lex.flags(&p.lower);
                    p.one_of(&["with", "for", "by", "about"])
                        || (f & GERUND != 0 || f & PAST != 0 && f & (NOUN | ADJ) == 0)
                            && !PLACED.contains(&p.lower.as_str())
                }) && next.is_some_and(|n| {
                    let f = c.flags(n);
                    n.lowercase()
                        && (f & (NOUN | PLURAL) != 0
                            && f & (ADVERB | lexicon::OTHER | GERUND | PARTICIPLE | ADJ) == 0
                            || matches!(n.lower.as_str(), "new" | "old" | "own" | "first")
                                && c.next(i + 1)
                                    .is_some_and(|h| c.flags(h) & (NOUN | PLURAL) != 0))
                        && !n.one_of(&[
                            "today",
                            "tonight",
                            "tomorrow",
                            "yesterday",
                            "time",
                            "times",
                            "part",
                            "half",
                            "lots",
                            "people",
                            "one",
                            "two",
                            "plenty",
                            "anything",
                            "something",
                            "nothing",
                            "everything",
                        ])
                }) =>
            {
                ("their", "\"their\" means belonging to them")
            }
            // "I never new this"
            "new"
                if next.is_some_and(|n| {
                    n.one_of(&[
                        "this", "that", "what", "how", "it", "about", "why", "where", "who", "him",
                        "her", "them", "you",
                    ])
                }) && prev.is_some_and(|p| {
                    p.one_of(&["i", "he", "she", "we", "they", "never", "already", "always"])
                }) =>
            {
                ("knew", "\"knew\" is the past of \"know\"")
            }
            "advice"
                if next.is_some_and(|n| {
                    n.one_of(&[
                        "me", "us", "him", "her", "them", "you", "on", "whether", "if",
                    ])
                }) && prev
                    .is_some_and(|p| p.one_of(MODALS) || p.one_of(&["to", "please", "kindly"])) =>
            {
                ("advise", "\"advise\" is the verb; \"advice\" is the noun")
            }
            "advise"
                if prev.is_some_and(|p| {
                    p.one_of(&[
                        "an", "some", "any", "my", "your", "good", "great", "bad", "his", "her",
                        "their", "our",
                    ])
                }) =>
            {
                ("advice", "\"advice\" is the noun; \"advise\" is the verb")
            }
            "payed" => ("paid", "the past of \"pay\" is \"paid\""),
            // "use there idea"
            "there"
                if prev.is_some_and(|p| {
                    let f = c.lex.flags(&p.lower);
                    f & VERB != 0
                        && f & (ADJ | ADVERB) == 0
                        && !PLACED.contains(&p.lower.as_str())
                        && !p.one_of(FUNCTION_WORDS)
                }) && next.is_some_and(|n| {
                    let f = c.flags(n);
                    n.lowercase()
                        && f & NOUN != 0
                        && f & (ADVERB | lexicon::OTHER | GERUND | PARTICIPLE | ADJ | VERB) == 0
                }) && c.before(
                    i,
                    8,
                    &[&[
                        "they",
                        "people",
                        "companies",
                        "students",
                        "them",
                        "who",
                        "children",
                        "parents",
                    ]],
                ) =>
            {
                ("their", "\"their\" means belonging to them")
            }
            // "its nothing new"
            "its"
                if next.is_some_and(|n| {
                    n.one_of(&[
                        "nothing",
                        "something",
                        "everything",
                        "anything",
                        "because",
                        "like",
                        "me",
                        "you",
                        "him",
                        "us",
                        "them",
                        "there",
                        "here",
                        "okay",
                        "ok",
                    ])
                }) =>
            {
                (
                    "it's",
                    "\"it's\" is \"it is\"; \"its\" means belonging to it",
                )
            }
            "lot's" if next.is_some_and(|n| n.is("of")) => {
                ("lots", "\"lots of\" has no apostrophe")
            }
            // "help they to understand"
            "they" | "he" | "she" | "we"
                if prev.is_some_and(|p| {
                    p.one_of(&[
                        "help", "helps", "helped", "let", "lets", "tell", "tells", "told", "allow",
                        "allows", "allowed", "teach", "teaches", "taught",
                    ])
                }) && next.is_some_and(|n| {
                    n.is("to")
                        || c.lex.flags(&n.lower) & VERB != 0
                            && c.lex.flags(&n.lower) & (THIRD | PAST) == 0
                            && !n.one_of(FUNCTION_WORDS)
                }) =>
            {
                (
                    match w {
                        "they" => "them",
                        "he" => "him",
                        "she" => "her",
                        _ => "us",
                    },
                    "the object form follows a verb",
                )
            }
            // "either to expensive, or"
            "to" if next.is_some_and(|n| {
                n.one_of(&[
                    "expensive",
                    "difficult",
                    "late",
                    "early",
                    "big",
                    "small",
                    "hard",
                    "easy",
                    "fast",
                    "slow",
                    "hot",
                    "cold",
                    "tired",
                    "busy",
                    "heavy",
                    "loud",
                    "dangerous",
                    "complicated",
                ])
            }) && c
                .toks
                .get(i + 2)
                .is_none_or(|x| x.kind == Kind::Punct && ".,!?;".contains(x.text.as_str()))
                && !prev.is_some_and(|p| {
                    p.one_of(&[
                        "from", "used", "easy", "hard", "close", "prone", "due", "next", "up",
                    ])
                }) =>
            {
                ("too", "\"too\" means \"more than enough\"")
            }
            // "these is", "people is"
            "is" | "was" | "has"
                if prev.is_some_and(|p| {
                    p.one_of(&["these", "those"])
                        || p.one_of(&["people", "children"])
                            && !c.before(i - 1, 5, &[&["of", "to", "for", "with", "about"]])
                            && (i < 2
                                || c.toks[i - 1].starts
                                || c.toks[i - 2].punct(',')
                                || c.toks[i - 2].one_of(&[
                                    "the", "these", "those", "many", "some", "most", "all",
                                    "young", "old", "other", "because", "that", "and", "but",
                                    "when", "if", "so", "few", "several", "more", "rich", "poor",
                                    "such",
                                ]))
                }) =>
            {
                (
                    match w {
                        "is" => "are",
                        "was" => "were",
                        _ => "have",
                    },
                    "the subject is plural",
                )
            }
            // "there prices are high"
            "there"
                if next.is_some_and(|n| {
                    let f = c.flags(n);
                    f & PLURAL != 0 && f & (NOUN | VERB | ADJ | ADVERB) == 0
                }) && c
                    .next(i + 1)
                    .is_some_and(|v| v.one_of(&["are", "were", "have"]))
                    && !prev.is_some_and(|p| p.one_of(BE) || p.one_of(&["be", "been"])) =>
            {
                ("their", "\"their\" means belonging to them")
            }
            // "their every day business"
            "every"
                if next.is_some_and(|n| n.is("day"))
                    && prev.is_some_and(|p| {
                        p.one_of(&[
                            "my", "your", "his", "her", "our", "their", "the", "an", "of", "for",
                        ])
                    })
                    && c.toks.get(i + 2).is_some_and(|x| {
                        x.kind == Kind::Word && x.spaced && !x.starts && c.flags(x) & NOUN != 0
                    }) =>
            {
                let n = &c.toks[i + 1];
                let m = "\"everyday\" is one word before a noun.".to_string();
                c.push(
                    "split_word",
                    Span::new(t.start, n.end),
                    LintKind::BoundaryError,
                    m,
                    vec![Suggestion::ReplaceWith(chars("everyday"))],
                );
                continue;
            }
            "lets"
                if (t.starts
                    || prev.is_some_and(|p| {
                        p.one_of(&["but", "so", "and", "then", "now", "ok", "okay", "well"])
                    })
                    || i > 0 && c.toks[i - 1].punct(','))
                    && next.is_some_and(|n| {
                        c.lex.flags(&n.lower) & VERB != 0 && !n.one_of(&["the", "a"])
                    }) =>
            {
                ("let's", "\"let's\" is \"let us\"")
            }
            "everyday" if end && prev.is_some() => (
                "every day",
                "\"everyday\" is an adjective; the time is \"every day\"",
            ),
            "effected"
                if prev.is_some_and(|p| {
                    p.one_of(BE)
                        || p.one_of(&[
                            "be", "been", "being", "not", "most", "really", "badly", "also",
                        ])
                }) || next
                    .is_some_and(|n| n.one_of(&["me", "us", "him", "her", "them", "by"])) =>
            {
                (
                    "affected",
                    "\"affect\" is the verb; \"effect\" is the result",
                )
            }
            "effect"
                if prev.is_some_and(|p| p.one_of(MODALS) || p.one_of(DO_NOT) || p.is("not"))
                    && next.is_some() =>
            {
                ("affect", "\"affect\" is the verb; \"effect\" is the result")
            }
            "affect" | "affects"
                if prev.is_some_and(|p| {
                    p.one_of(&[
                        "an", "no", "any", "side", "negative", "positive", "big", "huge", "bad",
                        "little", "adverse",
                    ])
                }) =>
            {
                (
                    if w == "affect" { "effect" } else { "effects" },
                    "\"effect\" is the result; \"affect\" is the verb",
                )
            }
            "loose"
                if prev.is_some_and(|p| {
                    p.one_of(MODALS) || p.one_of(DO_NOT) || p.one_of(&["to", "not", "gonna"])
                }) && next.is_some_and(|n| n.one_of(LOSE_OBJECTS)) =>
            {
                ("lose", "\"lose\" is the verb; \"loose\" means not tight")
            }
            "suppose"
                if prev.is_some_and(|p| p.one_of(BE) || p.one_of(&["m", "not"]))
                    && next.is_some_and(|n| n.is("to")) =>
            {
                ("supposed", "the phrase is \"supposed to\"")
            }
            _ => continue,
        };
        let m = format!("Use \"{to}\": {why}.");
        c.flag("confusion", i, LintKind::WordChoice, m, Some(to.into()));
    }
}

fn phrases(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        if c.word(i).is_none() {
            continue;
        }
        for (wrong, right, why) in PHRASES {
            let words: Vec<&str> = wrong.split(' ').collect();
            let fits = words.iter().enumerate().all(|(k, w)| {
                c.word(i + k)
                    .is_some_and(|t| t.lower == *w && (k == 0 || t.spaced && !t.starts))
            });
            if !fits {
                continue;
            }
            let last = i + words.len() - 1;
            // "could of course".
            if words.last() == Some(&"of") && c.next(last).is_some_and(|n| n.is("course")) {
                continue;
            }
            let span = Span::new(c.toks[i].start, c.toks[last].end);
            let fix = Suggestion::replace_with_match_case(chars(right), &chars(&c.toks[i].text));
            // Who is allowed is for the writer to say.
            let (message, fix) = if wrong.starts_with("allow") {
                (format!("{why}."), Vec::new())
            } else {
                (format!("Use \"{right}\": {why}."), vec![fix])
            };
            c.push("confusion", span, LintKind::WordChoice, message, fix);
            break;
        }
        // "I use to go" for "I used to go".
        if c.toks[i].is("use")
            && c.prev(i)
                .is_some_and(|p| p.one_of(&["i", "we", "they", "he", "she", "you"]))
            && c.next(i).is_some_and(|n| n.is("to"))
            && c.next(i + 1)
                .is_some_and(|v| c.flags(v) & VERB != 0 && c.flags(v) & (NOUN | ADJ) == 0)
            && !c.before(i, 4, &[DO, DO_NOT, MODALS])
        {
            c.flag(
                "confusion",
                i,
                LintKind::WordChoice,
                "A past habit is \"used to\".".into(),
                Some("used".into()),
            );
        }
    }
}

const SUBJECTS: &[&str] = &["i", "you", "he", "she", "it", "we", "they"];

const INFORMAL: &[(&str, &str)] = &[
    ("gonna", "going to"),
    ("wanna", "want to"),
    ("gotta", "have to"),
    ("kinda", "kind of"),
    ("sorta", "sort of"),
    ("dunno", "don't know"),
    ("lemme", "let me"),
    ("gimme", "give me"),
    ("thru", "through"),
    ("tho", "though"),
    ("cuz", "because"),
    ("coz", "because"),
    ("pls", "please"),
    ("plz", "please"),
    ("thx", "thanks"),
    ("nite", "night"),
    ("luv", "love"),
    ("altho", "although"),
    ("ur", "your"),
];

/// Verbs that take a clause: "I think it's time".
const CLAUSE_VERBS: &[&str] = &[
    "think",
    "know",
    "say",
    "believe",
    "guess",
    "hope",
    "feel",
    "hear",
    "see",
    "suppose",
    "assume",
    "figure",
    "realize",
    "understand",
    "find",
    "mean",
    "seem",
    "look",
    "sound",
    "decide",
    "agree",
    "argue",
    "claim",
    "note",
    "show",
    "suggest",
    "admit",
    "explain",
    "write",
    "add",
    "reply",
    "answer",
    "mention",
    "wish",
    "bet",
    "swear",
    "imagine",
    "doubt",
    "expect",
    "remember",
    "forget",
    "notice",
    "tell",
    "read",
    "pray",
    "reckon",
    "like",
    "feels",
    "seems",
    "looks",
    "check",
    "ensure",
    "sure",
    "wonder",
    "ask",
    "prove",
    "proves",
    "proved",
    "given",
    "knowing",
    "thinking",
    "saying",
    "meaning",
    "hoping",
    "assuming",
    "seeing",
    "considering",
    "provided",
];
/// Verbs that say where: "we went there today".
const PLACE_VERBS: &[&str] = &[
    "go", "goes", "going", "went", "gone", "get", "gets", "getting", "got", "gotten", "be", "been",
    "being", "live", "lives", "lived", "living", "stay", "stays", "stayed", "staying", "sit",
    "sits", "sat", "sitting", "stand", "stands", "stood", "standing", "work", "works", "worked",
    "working", "come", "comes", "came", "coming", "arrive", "arrived", "put", "puts", "putting",
    "leave", "left", "stop", "stopped", "hang", "hung", "lie", "lay", "wait", "waited", "remain",
    "remained", "sleep", "slept", "park", "parked", "drive", "drove", "walk", "walked", "move",
    "moved", "play", "played", "look", "looked", "stuck", "end", "ended", "fit", "belong",
    "belongs", "travel", "traveled", "fly", "flew", "head", "headed", "return", "returned", "run",
    "ran", "study", "studied", "meet", "met", "happen", "happened", "exist", "exists", "appear",
    "appeared", "die", "died", "grow", "grew", "start", "started", "begin", "began", "shop",
    "shopped", "swim", "swam", "sits", "visit", "visited", "stuck", "born",
];

/// Common words typed for one another where the words around them leave no doubt.
fn slips(c: &mut Ctx) {
    const PREPOSITIONS: &[&str] = &[
        "of", "in", "on", "with", "from", "by", "for", "at", "into", "about", "under", "through",
        "within", "despite", "behind", "than",
    ];
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let w = t.lower.as_str();
        let (prev, next) = (c.prev(i), c.next(i));
        let after = c.next(i + 1);
        let closes = c
            .toks
            .get(i + 2)
            .is_none_or(|x| x.starts || x.kind == Kind::Punct);
        // A verb that is nothing else, and no verb that takes a clause.
        let acts = |p: &Tok| {
            let f = c.lex.flags(&p.lower);
            f & (VERB | PAST | THIRD | GERUND) != 0
                // "opening" is a noun only as an -ing form is.
                && (f & (NOUN | ADVERB | PLURAL) == 0 || f & GERUND != 0 && f & (ADVERB | PLURAL) == 0)
                // "sold" is an adjective only as a participle is.
                && (f & ADJ == 0 || f & (PAST | GERUND) != 0)
                && !p.one_of(FUNCTION_WORDS)
                && !p.one_of(CLAUSE_VERBS)
                && !p.one_of(REPORTING)
                && !p.one_of(MODALS)
        };
        let thing = |x: &Tok| {
            let f = c.flags(x);
            x.lowercase()
                && (f & NOUN != 0 || x.is("own"))
                && f & (lexicon::OTHER | GERUND | PARTICIPLE | PAST) == 0
                // The list calls many nouns adverbs as well ("tail"); a counted noun is one.
                && (f & ADVERB == 0 || c.lex.flags(&x.lower) & lexicon::COUNT != 0)
        };
        let found: Option<(&str, &str)> = match w {
            // "wagged it's tail", "of it's own", "It's durability is great".
            "it's"
                if next.is_some_and(|n| {
                    thing(n)
                        && !n.one_of(&[
                            "time",
                            "fun",
                            "home",
                            "summer",
                            "winter",
                            "spring",
                            "fall",
                            "lunch",
                            "dinner",
                            "day",
                            "night",
                            "morning",
                            "people",
                            "something",
                            "nothing",
                            "everything",
                            "part",
                            "kind",
                            "sort",
                            "money",
                            "business",
                            "work",
                            "one",
                            "none",
                            "worth",
                            "ok",
                            "like",
                            "fine",
                            "half",
                        ])
                }) && (prev.is_some_and(|p| {
                    p.one_of(PREPOSITIONS) && !c.prev(i - 1).is_some_and(|x| x.is("what"))
                        || acts(p)
                }) && !next.is_some_and(|n| {
                    c.flags(n) & ADJ != 0
                        && prev.is_some_and(|p| !p.one_of(PREPOSITIONS))
                        && n.one_of(&[
                            "cold",
                            "dark",
                            "light",
                            "fine",
                            "wrong",
                            "right",
                            "safe",
                            "secret",
                            "normal",
                            "standard",
                            "good",
                            "bad",
                            "clear",
                            "okay",
                            "cool",
                            "hot",
                            "real",
                            "fair",
                            "legal",
                            "illegal",
                            "possible",
                            "true",
                            "false",
                            "key",
                            "empty",
                            "full",
                            "open",
                            "close",
                            "free",
                            "ready",
                            "common",
                            "perfect",
                            "simple",
                            "total",
                            "wet",
                            "dry",
                            "flat",
                            "plain",
                            "sound",
                            "level",
                            "even",
                            "kind",
                            "mean",
                            "novel",
                            "public",
                            "private",
                            "special",
                            "general",
                            "final",
                            "particular",
                            "past",
                            "present",
                            "future",
                            "official",
                            "necessary",
                            "essential",
                            "equal",
                            "native",
                            "terminal",
                            "criminal",
                        ])
                }) || after
                    .is_some_and(|v| v.one_of(&["is", "was", "are", "were", "has"]))
                    && next.is_some_and(|n| c.flags(n) & (ADJ | VERB) == 0)) =>
            {
                Some((
                    "its",
                    "\"its\" means belonging to it; \"it's\" is \"it is\"",
                ))
            }
            // "sold there house", "with there friends".
            "there"
                if next.is_some_and(|n| {
                    let f = c.flags(n);
                    n.lowercase()
                        && f & (NOUN | PLURAL) != 0
                        && f & (lexicon::OTHER | GERUND | PARTICIPLE | PAST) == 0
                        && (f & (ADVERB | ADJ) == 0 || c.lex.flags(&n.lower) & lexicon::COUNT != 0)
                        && !n.one_of(&[
                            "today",
                            "tomorrow",
                            "tonight",
                            "yesterday",
                            "one",
                            "people",
                            "time",
                            "way",
                            "lots",
                            "plenty",
                            "things",
                            "something",
                            "nothing",
                        ])
                }) && prev.is_some_and(|p| {
                    p.one_of(&["of", "with", "for", "about", "at", "by"])
                        && !c.prev(i - 1).is_some_and(|x| x.is("out"))
                        || acts(p) && !p.one_of(PLACE_VERBS)
                }) && !after.is_some_and(|v| {
                    v.one_of(BE) || v.one_of(MODALS) || v.one_of(HAVE) || v.one_of(DO)
                }) =>
            {
                Some((
                    "their",
                    "\"their\" means belonging to them; \"there\" is a place",
                ))
            }
            // "treat there employees", "to there customers".
            "there"
                if next.is_some_and(|n| {
                    let f = c.flags(n);
                    n.lowercase()
                        && f & PLURAL != 0
                        && f & (lexicon::OTHER | ADVERB | THIRD | NOUN | ADJ) == 0
                        && !n.one_of(&["people", "lots", "things", "times", "days", "others"])
                }) && prev.is_some_and(|p| {
                    let f = c.lex.flags(&p.lower);
                    p.is("to")
                        || f & (VERB | PAST | THIRD | GERUND) != 0
                            && f & ADVERB == 0
                            && !p.one_of(FUNCTION_WORDS)
                            && !p.one_of(PLACE_VERBS)
                            && !p.one_of(CLAUSE_VERBS)
                            && !p.one_of(REPORTING)
                }) && !after.is_some_and(|v| {
                    v.one_of(BE) || v.one_of(MODALS) || v.one_of(HAVE) || v.one_of(DO)
                }) =>
            {
                Some((
                    "their",
                    "\"their\" means belonging to them; \"there\" is a place",
                ))
            }
            // "every one knows".
            "every"
                if next.is_some_and(|n| n.is("one"))
                    && after.is_some_and(|v| {
                        let f = c.flags(v);
                        v.one_of(&["is", "was", "has", "knows", "does"])
                            || f & THIRD != 0 && f & (NOUN | PLURAL | ADJ) == 0
                    }) =>
            {
                let (a, b) = (&c.toks[i], &c.toks[i + 1]);
                c.push(
                    "split_word",
                    Span::new(a.start, b.end),
                    LintKind::BoundaryError,
                    "\"everyone\" is one word when it means all people.".into(),
                    vec![Suggestion::replace_with_match_case(
                        chars("everyone"),
                        &chars(&a.text),
                    )],
                );
                None
            }
            // "about you payment status".
            "you"
                if prev.is_some_and(|p| p.one_of(&["about", "of", "for", "with", "from"]))
                    && next.is_some_and(|n| {
                        let f = c.flags(n);
                        n.lowercase()
                            && f & NOUN != 0
                            && f & (lexicon::OTHER | ADVERB | ADJ | VERB | GERUND | PLURAL) == 0
                    })
                    && after.is_some_and(|n| {
                        let f = c.flags(n);
                        n.lowercase() && f & NOUN != 0 && f & (lexicon::OTHER | VERB) == 0
                    }) =>
            {
                Some(("your", "\"your\" means belonging to you"))
            }
            // "to know were we stand".
            "were"
                if prev.is_some_and(|p| {
                    p.one_of(&[
                        "know",
                        "knows",
                        "knew",
                        "see",
                        "wonder",
                        "tell",
                        "ask",
                        "asked",
                        "find",
                        "remember",
                        "understand",
                        "idea",
                        "exactly",
                        "somewhere",
                        "anywhere",
                        "everywhere",
                        "place",
                        "from",
                    ])
                }) && next.is_some_and(|n| n.one_of(SUBJECTS))
                    && after.is_some_and(|v| {
                        c.lex.flags(&v.lower) & (VERB | THIRD | PAST) != 0
                            || v.one_of(MODALS)
                            || v.one_of(BE)
                    }) =>
            {
                Some(("where", "\"where\" asks for a place; \"were\" is the verb"))
            }
            // "have you every traveled", "every since".
            "every"
                if next.is_some_and(|n| n.is("since"))
                    || prev.is_some_and(|p| p.one_of(&["hardly", "if", "than"])) && closes
                    || prev.is_some_and(|p| {
                        p.one_of(HAVE)
                            || p.one_of(SUBJECTS) && c.prev(i - 1).is_some_and(|h| h.one_of(HAVE))
                    }) && next.is_some_and(|n| {
                        let f = c.flags(n);
                        f & (PAST | PARTICIPLE) != 0 && f & (NOUN | PLURAL) == 0
                    }) =>
            {
                Some(("ever", "\"ever\" means at any time; \"every\" counts"))
            }
            // "want too go".
            "too"
                if prev.is_some_and(|p| {
                    p.one_of(&[
                        "going", "want", "wants", "wanted", "need", "needs", "needed", "have",
                        "has", "had", "able", "trying", "tried", "supposed", "how", "order",
                        "decided", "used", "like", "love",
                    ])
                }) && next.is_some_and(|n| {
                    let f = c.flags(n);
                    f & VERB != 0
                        && (f & (ADJ | ADVERB) == 0
                            || n.one_of(&["go", "be", "do", "get", "see", "come", "have", "make"]))
                        && !n.one_of(TOO_SOON)
                }) =>
            {
                Some((
                    "to",
                    "\"to\" goes with the verb; \"too\" means \"more than enough\"",
                ))
            }
            // "skip te rest".
            // "one that s just for you".
            "s" if t.text == "s"
                && t.spaced
                && next.is_some()
                && prev.is_some_and(|p| {
                    p.one_of(&[
                        "that", "it", "what", "he", "she", "there", "who", "here", "let", "where",
                        "how",
                    ])
                }) =>
            {
                let p = &c.toks[i - 1];
                let to = format!("{}'s", p.text);
                c.push(
                    "contraction",
                    Span::new(p.start, t.end),
                    LintKind::Punctuation,
                    format!("The contraction is written \"{to}\"."),
                    vec![Suggestion::ReplaceWith(chars(&to))],
                );
                None
            }
            "te" if t.lowercase()
                && prev.is_some_and(|p| !p.one_of(&["the", "a", "la", "de"]))
                && next
                    .is_some_and(|n| n.lowercase() && c.flags(n) & (NOUN | ADJ | PLURAL) != 0) =>
            {
                Some(("the", "a letter is missing"))
            }
            _ => None,
        };
        if let Some((to, why)) = found {
            let m = format!("Use \"{to}\": {why}.");
            c.flag("confusion", i, LintKind::WordChoice, m, Some(to.into()));
        }
    }
}

const TOO_SOON: &[&str] = &[
    "much", "many", "long", "far", "close", "open", "clean", "back",
];

fn informal(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        // "what r the rules".
        let are = t.text == "r"
            && c.prev(i).is_some_and(|p| {
                p.one_of(&[
                    "what", "they", "we", "you", "how", "where", "who", "there", "why",
                ])
            })
            && c.next(i).is_some();
        if are {
            let m = "\"r\" is text-message spelling for \"are\".".to_string();
            c.flag("informal", i, LintKind::Style, m, Some("are".into()));
            continue;
        }
        let Some(t) = c.word(i) else { continue };
        if let Some((_, to)) = INFORMAL.iter().find(|(w, _)| *w == t.lower) {
            let m = format!("\"{}\" is a spoken form; in writing, \"{to}\".", t.text);
            c.flag("informal", i, LintKind::Style, m, Some(to.to_string()));
        }
    }
}

/// A prefix written apart from its word ("un known", "dis agreed").
fn prefixes(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let Some(n) = c.next(i) else { continue };
        if !t.one_of(&["un", "dis", "mis", "non", "mid"]) || !n.lowercase() {
            continue;
        }
        let joined = format!("{}{}", t.lower, n.lower);
        let hyphened = format!("{}-{}", t.lower, n.lower);
        let to = if c.lex.get(&joined).is_some() {
            joined
        } else if t.lower == "non" && c.lex.get(&n.lower).is_some() {
            hyphened
        } else {
            continue;
        };
        let m = format!("\"{}\" is a prefix, not a word: \"{to}\".", t.text);
        c.push(
            "split_word",
            Span::new(t.start, n.end),
            LintKind::BoundaryError,
            m,
            vec![Suggestion::replace_with_match_case(
                chars(&to),
                &chars(&t.text),
            )],
        );
    }
}

/// Words that sound alike, told apart by the word on either side.
fn homophones(c: &mut Ctx) {
    const ITS_IS: &[&str] = &[
        "simply",
        "really",
        "very",
        "just",
        "so",
        "too",
        "quite",
        "pretty",
        "also",
        "always",
        "never",
        "still",
        "only",
        "probably",
        "definitely",
        "actually",
        "basically",
        "almost",
        "already",
        "usually",
        "completely",
        "totally",
        "extremely",
        "in",
        "on",
        "at",
        "for",
        "about",
        "like",
        "from",
        "been",
        "going",
        "gonna",
        "got",
        "called",
        "located",
        "supposed",
        "based",
        "done",
        "gone",
        "getting",
        "being",
        "coming",
        "raining",
        "what",
        "how",
        "that",
        "why",
        "where",
        "when",
        "who",
        "he",
        "she",
        "they",
        "we",
        "you",
        "i",
        "more",
        "less",
        "worth",
        "ok",
        "okay",
        "fine",
        "true",
        "hard",
        "easy",
        "possible",
        "important",
        "good",
        "great",
        "bad",
        "nice",
        "better",
    ];
    const YOU_ARE: &[&str] = &[
        "going",
        "gonna",
        "welcome",
        "wrong",
        "sure",
        "so",
        "really",
        "just",
        "in",
        "at",
        "on",
        "from",
        "here",
        "there",
        "still",
        "always",
        "never",
        "probably",
        "also",
        "being",
        "doing",
        "looking",
        "getting",
        "making",
        "trying",
        "talking",
        "having",
        "coming",
        "saying",
        "kidding",
        "joking",
        "done",
        "gone",
        "supposed",
        "allowed",
        "able",
        "ready",
        "stupid",
        "crazy",
        "lucky",
        "correct",
        "interested",
        "willing",
        "happy",
    ];
    const TOO_MUCH: &[&str] = &[
        "far",
        "tight",
        "much",
        "many",
        "late",
        "early",
        "big",
        "small",
        "long",
        "short",
        "hard",
        "easy",
        "fast",
        "slow",
        "high",
        "low",
        "hot",
        "cold",
        "old",
        "young",
        "expensive",
        "difficult",
        "bad",
        "few",
        "often",
        "soon",
        "tired",
        "busy",
        "heavy",
        "loud",
        "quiet",
        "dark",
        "large",
        "close",
        "deep",
    ];
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let w = t.lower.as_str();
        let (prev, next) = (c.prev(i), c.next(i));
        let after = c.next(i + 1);
        // The word after next cannot be the noun of the phrase: nothing, punctuation, or a
        // word that is no noun.
        let phrase_ends = c.next(i).is_some()
            && !c.toks.get(i + 2).is_some_and(|x| {
                x.spaced
                    && !x.starts
                    && (x.kind == Kind::Opaque
                        || x.kind == Kind::Word && c.flags(x) & (NOUN | PLURAL) != 0)
            })
            && !c.toks.get(i + 2).is_some_and(|x| !x.spaced && x.punct('-'));
        let noun = |x: &Tok| {
            let f = c.flags(x);
            x.lowercase() && f & NOUN != 0 && f & (ADVERB | lexicon::OTHER) == 0
        };
        let (to, why): (&str, &str) = match w {
            "its" if next.is_some_and(|n| n.one_of(ITS_IS)) && phrase_ends => (
                "it's",
                "\"it's\" is \"it is\"; \"its\" means belonging to it",
            ),
            // "since it's creation"
            "it's"
                if prev.is_some_and(|p| {
                    p.one_of(&["since", "after", "before", "until", "during"])
                }) && next.is_some_and(|n| {
                    let f = c.flags(n);
                    n.lowercase()
                        && f & NOUN != 0
                        && f & !(NOUN | PLURAL | lexicon::MASS) & 0x3fff == 0
                        && !n.is("time")
                }) =>
            {
                (
                    "its",
                    "\"its\" means belonging to it; \"it's\" is \"it is\"",
                )
            }
            "your"
                if next.is_some_and(|n| n.one_of(YOU_ARE))
                    && phrase_ends
                    && !next.is_some_and(|n| {
                        n.one_of(&["new", "right", "welcome", "interested", "happy"])
                            && after.is_some()
                    }) =>
            {
                (
                    "you're",
                    "\"you're\" is \"you are\"; \"your\" means belonging to you",
                )
            }
            // "on you plate", "thanks for you cooperation"
            "you"
                if prev.is_some_and(|p| {
                    p.one_of(&["on", "for", "of", "in", "with", "at", "from", "about", "to"])
                }) && next.is_some_and(|n| {
                    noun(n)
                        && c.flags(n) & (ADJ | GERUND | PARTICIPLE) == 0
                        && !n.one_of(&[
                            "guys",
                            "people",
                            "folks",
                            "all",
                            "two",
                            "three",
                            "both",
                            "kids",
                            "lot",
                            "ladies",
                            "gentlemen",
                            "boys",
                            "girls",
                            "men",
                            "women",
                            "today",
                            "tomorrow",
                            "tonight",
                            "yesterday",
                            "one",
                            "kind",
                            "sir",
                            "man",
                            "dude",
                            "honey",
                            "ma'am",
                        ])
                }) && (c
                    .toks
                    .get(i + 2)
                    .is_none_or(|x| x.starts || x.kind == Kind::Punct)
                    || after.is_some_and(|x| {
                        x.one_of(&[
                            "and", "or", "is", "was", "in", "on", "at", "for", "to", "of",
                        ])
                    }))
                    && !c.prev(i.saturating_sub(1)).is_some_and(|x| {
                        x.one_of(&["up", "depends", "depend", "thank", "thanks"])
                            && prev.is_some_and(|p| p.is("to"))
                    }) =>
            {
                ("your", "\"your\" means belonging to you")
            }
            "to" if next.is_some_and(|n| n.one_of(TOO_MUCH))
                && (c
                    .toks
                    .get(i + 2)
                    .is_none_or(|x| x.starts || x.kind == Kind::Punct)
                    || after.is_some_and(|x| {
                        x.one_of(&[
                            "into", "in", "on", "for", "to", "at", "from", "with", "and", "but",
                        ])
                    }))
                && prev.is_some_and(|p| {
                    let f = c.lex.flags(&p.lower);
                    !p.one_of(&[
                        "from",
                        "close",
                        "due",
                        "up",
                        "next",
                        "used",
                        "prone",
                        "go",
                        "went",
                        "come",
                        "back",
                        "near",
                        "equal",
                        "similar",
                        "down",
                        "on",
                        "access",
                        "according",
                    ]) && (p.one_of(BE)
                        || p.one_of(&[
                            "them", "it", "him", "her", "me", "us", "way", "far", "be", "been",
                            "bit", "little", "just", "not", "was", "is",
                        ])
                        || f & (VERB | THIRD | PAST | GERUND) != 0 && f & (NOUN | ADJ) == 0)
                }) =>
            {
                ("too", "\"too\" means \"more than enough\"")
            }
            // "they where skittish"
            "where"
                if prev.is_some_and(|p| p.one_of(&["we", "they", "you", "there"]))
                    && next.is_some_and(|n| {
                        let f = c.flags(n);
                        (f & (ADJ | PARTICIPLE | GERUND) != 0
                            || n.one_of(&[
                                "not", "a", "the", "very", "so", "all", "in", "on", "at",
                            ]))
                            && !n.one_of(&[
                                "possible",
                                "applicable",
                                "necessary",
                                "appropriate",
                                "needed",
                                "required",
                                "available",
                            ])
                    }) =>
            {
                ("were", "\"were\" is the verb; \"where\" asks for a place")
            }
            // "to know were we stand"
            "were"
                if next.is_some_and(|n| n.one_of(SUBJECTS) || n.is("the"))
                    && after.is_some_and(|v| {
                        let f = c.lex.flags(&v.lower);
                        f & VERB != 0
                            && f & (ADJ | PARTICIPLE | GERUND | ADVERB | NOUN) == 0
                            && !v.one_of(FUNCTION_WORDS)
                    })
                    && prev.is_some() =>
            {
                ("where", "\"where\" asks for a place; \"were\" is the verb")
            }
            // "the don't bite"
            "the"
                if next.is_some_and(|n| {
                    n.one_of(&[
                        "don't",
                        "didn't",
                        "can't",
                        "won't",
                        "aren't",
                        "weren't",
                        "couldn't",
                        "wouldn't",
                        "shouldn't",
                        "haven't",
                        "are",
                        "were",
                    ])
                }) && !t.all_caps() =>
            {
                ("they", "\"they\" is the subject of the verb")
            }
            "loose"
                if prev.is_some_and(|p| {
                    p.one_of(MODALS) || p.one_of(DO_NOT) || p.one_of(&["to", "gonna"])
                }) && !next.is_some_and(|n| {
                    c.flags(n) & (NOUN | PLURAL) != 0
                        && !n.one_of(&[
                            "weight",
                            "money",
                            "time",
                            "control",
                            "hope",
                            "interest",
                            "focus",
                            "track",
                            "touch",
                            "faith",
                            "sight",
                            "patience",
                            "data",
                            "customers",
                        ])
                }) =>
            {
                ("lose", "\"lose\" is the verb; \"loose\" means not tight")
            }
            // "lighter then the others"
            "then"
                if prev.is_some_and(|p| {
                    c.flags(p) & COMPARATIVE != 0
                        && p.lower.ends_with("er")
                        && !p.one_of(&[
                            "later", "after", "over", "other", "another", "either", "neither",
                            "rather", "ever", "never",
                        ])
                }) && next.is_some_and(|n| {
                    n.one_of(&[
                        "the", "a", "an", "i", "you", "he", "she", "we", "they", "it", "that",
                        "this", "my", "your", "any", "ever", "before", "usual", "expected", "most",
                        "other", "those", "these", "his", "her", "our", "their", "me", "him", "us",
                        "them",
                    ]) || n.kind == Kind::Number
                }) =>
            {
                ("than", "use \"than\" to compare; \"then\" is about time")
            }
            "wether" => ("whether", "a \"wether\" is a sheep"),
            "eg" | "ie"
                if t.lowercase()
                    && !c
                        .toks
                        .get(i + 1)
                        .is_some_and(|x| !x.spaced && x.kind != Kind::Punct) =>
            {
                let dotted = c.toks.get(i + 1).is_some_and(|x| !x.spaced && x.punct('.'));
                (
                    match (w, dotted) {
                        ("eg", true) => "e.g",
                        ("eg", false) => "e.g.",
                        (_, true) => "i.e",
                        _ => "i.e.",
                    },
                    "the abbreviation has two full stops",
                )
            }
            "than" if t.starts && next.is_some_and(|n| n.one_of(SUBJECTS) || n.is("the")) => {
                ("then", "\"then\" is about time; \"than\" compares")
            }
            // "a friend who's aunt disappeared"
            "who's"
                if next.is_some_and(|n| {
                    let f = c.flags(n);
                    n.lowercase()
                        && f & NOUN != 0
                        && f & !(NOUN | PLURAL | lexicon::MASS) & 0x3fff == 0
                }) && after.is_some_and(|v| {
                    c.lex.flags(&v.lower) & PAST != 0
                        || v.one_of(&["is", "was", "are", "were", "has", "had"])
                }) =>
            {
                (
                    "whose",
                    "\"whose\" means belonging to whom; \"who's\" is \"who is\"",
                )
            }
            _ => continue,
        };
        let m = format!("Use \"{to}\": {why}.");
        c.flag("confusion", i, LintKind::WordChoice, m, Some(to.into()));
    }
}

/// People and animals whose plural is often written for the possessive ("my cats name").
const OWNERS: &[&str] = &[
    "cat",
    "dog",
    "horse",
    "kid",
    "parent",
    "friend",
    "sister",
    "brother",
    "mom",
    "dad",
    "grandma",
    "grandpa",
    "mare",
    "husband",
    "wife",
    "daughter",
    "son",
    "teacher",
    "doctor",
    "vet",
    "neighbor",
    "neighbour",
    "boyfriend",
    "girlfriend",
    "boss",
    "mother",
    "father",
    "visitor",
    "animal",
    "student",
    "customer",
    "uncle",
    "aunt",
    "cousin",
    "driver",
    "owner",
    "child",
    "baby",
    "girl",
    "boy",
    "woman",
    "man",
    "people",
    "company",
    "author",
    "user",
    "client",
];

fn apostrophes(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        let Some(t) = c.word(i) else { continue };
        let w = t.lower.as_str();
        let (prev, next) = (c.prev(i), c.next(i));
        // "my cats name": a plural where a possessive is meant.
        if let Some(n) = next
            && prev.is_some_and(|p| p.one_of(&["my", "your", "his", "her", "our", "their", "the"]))
            && let Some(owner) = c.lex.singular(w)
            && OWNERS.contains(&owner.as_str())
            && owner != w
            && n.lowercase()
            && c.flags(n) & NOUN != 0
            && c.flags(n) & (ADJ | ADVERB | PLURAL | lexicon::OTHER | GERUND) == 0
            && (c.flags(n) & VERB == 0
                || c.toks.get(i + 2).is_none_or(|x| {
                    x.starts || x.kind == Kind::Punct || x.one_of(BE) || x.is("and")
                }))
            && !c.starts_noun_phrase(i + 2)
            && !n.one_of(&[
                "association",
                "club",
                "group",
                "union",
                "day",
                "night",
                "section",
                "area",
                "list",
                "room",
                "team",
                "league",
                "school",
                "program",
            ])
        {
            let m = format!(
                "\"{}\" owns the {}: write \"{owner}'s\" (or \"{w}'\" for several).",
                t.text, n.text
            );
            let fix = vec![
                Suggestion::replace_with_match_case(chars(&format!("{owner}'s")), &chars(&t.text)),
                Suggestion::replace_with_match_case(chars(&format!("{w}'")), &chars(&t.text)),
            ];
            c.push(
                "contraction",
                Span::new(t.start, t.end),
                LintKind::Punctuation,
                m,
                fix,
            );
            continue;
        }
        // "these area's", "Monday's are": an apostrophe in a plain plural.
        if let Some(stem) = w.strip_suffix("'s")
            && c.lex.flags(stem) & NOUN != 0
            && !FUNCTION_WORDS.contains(&stem)
            && !matches!(
                stem,
                "what"
                    | "who"
                    | "where"
                    | "here"
                    | "how"
                    | "let"
                    | "one"
                    | "everyone"
                    | "someone"
                    | "everything"
                    | "something"
                    | "nothing"
            )
            && (prev.is_some_and(|p| {
                p.one_of(&[
                    "these", "those", "many", "several", "few", "both", "various",
                ]) || p.one_of(NUMBERS)
            }) || next.is_some_and(|n| n.one_of(&["are", "were"]))
                && (t.starts
                    || prev.is_some_and(|p| {
                        p.one_of(&[
                            "the", "these", "those", "and", "my", "our", "all", "most", "some",
                        ])
                    })))
            && let Some(plural) = c.lex.plural(stem)
        {
            let m = format!("A plural takes no apostrophe: \"{plural}\".");
            c.push(
                "contraction",
                Span::new(t.start, t.end),
                LintKind::Punctuation,
                m,
                vec![Suggestion::replace_with_match_case(
                    chars(&plural),
                    &chars(&t.text),
                )],
            );
        }
    }
}

/// A missing comma where one clause ends and the next begins.
fn commas(c: &mut Ctx) {
    const OPENERS: &[&str] = &[
        "if", "when", "although", "though", "because", "while", "once", "unless", "whenever",
    ];
    let comma = |c: &mut Ctx, at: usize, why: &str| {
        let t = &c.toks[at];
        c.push(
            "comma",
            Span::new(t.start, t.end),
            LintKind::Punctuation,
            why.to_string(),
            vec![Suggestion::InsertAfter(vec![','])],
        );
    };
    let mut i = 0;
    while i < c.toks.len() {
        let end = (i + 1..c.toks.len())
            .find(|k| c.toks[*k].starts)
            .unwrap_or(c.toks.len());
        let words = |a: usize, b: usize| {
            (a..b).all(|k| {
                c.toks[k].kind != Kind::Punct && !c.toks[k].techy && c.toks[k].breaks == 0 || k == a
            })
        };
        // "If you want a product you give them money."
        if c.toks[i].one_of(OPENERS) && c.toks[i].kind == Kind::Word {
            let stop = (i..end)
                .find(|k| c.toks[*k].kind == Kind::Punct)
                .unwrap_or(end);
            let at = (i + 3..stop.saturating_sub(1)).find(|&k| {
                let (before, subject, verb) = (&c.toks[k - 1], &c.toks[k], &c.toks[k + 1]);
                let fb = c.flags(before);
                let fv = c.lex.flags(&verb.lower);
                subject.one_of(SUBJECTS)
                    && subject.lower != "it"
                    && subject.lower != "you"
                    && before.kind == Kind::Word
                    && !before.one_of(FUNCTION_WORDS)
                    && fb & (NOUN | PLURAL | ADJ) != 0
                    && fb & (VERB | PAST | THIRD | GERUND | lexicon::OTHER) == 0
                    && (verb.one_of(MODALS)
                        || verb.one_of(BE)
                        || verb.one_of(HAVE)
                        || verb.one_of(DO)
                        || verb.one_of(DO_NOT)
                        || fv & (VERB | PAST | THIRD) != 0)
                    && words(i, k + 2)
            });
            // "When you are successful you will have a reason": the same subject again.
            let again = || {
                let who = c.toks.get(i + 1).filter(|t| t.one_of(SUBJECTS))?;
                (i + 4..stop.saturating_sub(1)).find(|&k| {
                    let (before, subject, verb) = (&c.toks[k - 1], &c.toks[k], &c.toks[k + 1]);
                    let fb = c.flags(before);
                    subject.lower == who.lower
                        && before.kind == Kind::Word
                        && fb & (NOUN | PLURAL | ADJ) != 0
                        && fb & (VERB | PAST | THIRD | GERUND | lexicon::OTHER) == 0
                        && (verb.one_of(MODALS) || verb.one_of(BE) || verb.one_of(DO_NOT))
                        && words(i, k + 2)
                })
            };
            if let Some(k) = at.or_else(again) {
                comma(
                    c,
                    k - 1,
                    "A comma separates the opening clause from the main one.",
                );
            }
        }
        // "In a market economy the price must reflect it": a noun of the opening phrase, then
        // the subject, with no verb before it.
        let lead = usize::from(
            c.toks[i].one_of(&["so", "and", "but"]) && i + 1 < end && c.toks[i + 1].spaced,
        );
        {
            let i = i + lead;
            let first = &c.toks[i];
            if first.kind == Kind::Word
                && first.one_of(&[
                    "in", "on", "at", "for", "with", "after", "before", "during", "by", "from",
                    "as", "without", "despite", "even",
                ])
            {
                let stop = (i..end)
                    .find(|k| c.toks[*k].kind == Kind::Punct)
                    .unwrap_or(end);
                let verbal = |t: &Tok| {
                    let f = c.lex.flags(&t.lower);
                    t.one_of(BE)
                        || t.one_of(HAVE)
                        || t.one_of(DO)
                        || t.one_of(MODALS)
                        || t.one_of(DO_NOT)
                        || t.one_of(&["be", "been", "being"])
                        || f & (PAST | THIRD | GERUND | VERB) != 0
                            && f & (NOUN | PLURAL | ADJ) == 0
                            && !t.one_of(FUNCTION_WORDS)
                };
                let at = (i + 2..(i + 8).min(stop.saturating_sub(1))).find(|&k| {
                    let before = &c.toks[k - 1];
                    let fb = c.flags(before);
                    c.toks[k].one_of(&[
                    "i",
                    "we",
                    "they",
                    "he",
                    "she",
                    "you",
                    "it",
                    "there",
                    "the",
                    "all",
                    "this",
                    "these",
                    "many",
                    "some",
                    "people",
                    "different",
                    "our",
                    "my",
                ]) && before.kind == Kind::Word
                    && !before.one_of(FUNCTION_WORDS)
                    && before.lowercase()
                    && fb & (NOUN | PLURAL) != 0
                    && fb & lexicon::OTHER == 0
                    && !before.one_of(&[
                        "all", "both", "half", "kind", "sort", "lot", "one", "time", "way",
                    ])
                    // "young people" is one subject.
                    && !(c.toks[k].is("people") && fb & ADJ != 0)
                });
                if let Some(k) = at
                    && !(i..k)
                        .any(|j| verbal(&c.toks[j]) || c.lex.flags(&c.toks[j].lower) & GERUND != 0)
                    && words(i, k + 1)
                    && !(c.toks[k].one_of(&[
                        "the",
                        "all",
                        "this",
                        "these",
                        "many",
                        "some",
                        "different",
                        "our",
                        "my",
                        "people",
                    ]) && first.one_of(&["as", "even", "for", "with", "by", "from"]))
                {
                    comma(c, k - 1, "A comma closes the opening phrase.");
                }
            }
        }
        for k in i + 3..end.saturating_sub(1) {
            let (before, t, next) = (&c.toks[k - 1], &c.toks[k], &c.toks[k + 1]);
            if before.kind != Kind::Word
                || before.techy
                || !t.spaced
                || t.breaks > 0
                || next.kind != Kind::Word
                || !next.spaced
            {
                continue;
            }
            if t.is("but")
                && !before.one_of(&[
                    "nothing",
                    "anything",
                    "all",
                    "everything",
                    "last",
                    "not",
                    "none",
                    "cannot",
                    "can't",
                    "couldn't",
                    "no",
                    "one",
                    "anyone",
                    "everyone",
                    "and",
                    "or",
                    "who",
                    "what",
                    "anywhere",
                    "everywhere",
                ])
                && !next.one_of(&["also", "not", "for", "one", "a", "an", "rather"])
                && !c.before(
                    k,
                    6,
                    &[&[
                        "not",
                        "only",
                        "anything",
                        "nothing",
                        "all",
                        "everything",
                        "no",
                        "never",
                        "n't",
                        "don't",
                        "doesn't",
                        "didn't",
                        "isn't",
                        "wasn't",
                    ]],
                )
                && k - i >= 4
            {
                comma(
                    c,
                    k - 1,
                    "A comma goes before \"but\" when it joins two clauses.",
                );
                continue;
            }
            if (t.is("especially")
                && next.one_of(&[
                    "when", "in", "for", "if", "the", "on", "at", "with", "those", "since",
                    "because", "during", "among",
                ])
                || t.is("such") && next.is("as"))
                && c.flags(before) & (NOUN | PLURAL) != 0
                && c.flags(before) & (lexicon::OTHER | ADVERB) == 0
                && !before.one_of(FUNCTION_WORDS)
            {
                comma(c, k - 1, "A comma sets off what is added to the sentence.");
                continue;
            }
            if t.is("however")
                && c.flags(next) & (ADJ | ADVERB) == 0
                && !before.one_of(&["and", "but"])
                && k + 1 < end
            {
                let span = Span::new(before.end, t.end);
                let m = "\"however\" inside a sentence stands between commas.".to_string();
                c.push(
                    "comma",
                    span,
                    LintKind::Punctuation,
                    m,
                    vec![Suggestion::ReplaceWith(chars(", however,"))],
                );
            }
        }
        for k in i + 3..end.saturating_sub(1) {
            // "the subject which was a mystery": a clause that adds, set off by a comma.
            if c.toks[k].is("which")
                && c.toks[k].spaced
                && c.toks[k - 1].kind == Kind::Word
                && !c.toks[k - 1].techy
                && c.flags(&c.toks[k - 1]) & (NOUN | PLURAL) != 0
                && c.flags(&c.toks[k - 1]) & (VERB | lexicon::OTHER | ADVERB | ADJ) == 0
                && (c.toks[k + 1].one_of(&[
                    "is", "was", "are", "were", "has", "means", "makes", "can", "will", "would",
                    "may",
                ]))
            {
                let t = &c.toks[k - 1];
                c.push(
                    "comma",
                    Span::new(t.start, t.end),
                    LintKind::Punctuation,
                    "A comma goes before \"which\" when the clause adds to the sentence; use \"that\" when it defines.".into(),
                    vec![Suggestion::InsertAfter(vec![','])],
                );
            }
        }
        i = end;
    }
}

/// A word with a digit or a symbol typed into it ("lo9nger", "co$t").
fn garbled(c: &mut Ctx) {
    let mut a = 0;
    while a < c.toks.len() {
        let mut b = a + 1;
        while b < c.toks.len() && !c.toks[b].spaced {
            b += 1;
        }
        // Without the punctuation of the sentence around it.
        let edge = |t: &Tok| t.kind == Kind::Punct && ".,!?;:)(\"'".contains(t.text.as_str());
        let (mut x, mut y) = (a, b);
        while y > x && edge(&c.toks[y - 1]) {
            y -= 1;
        }
        while x < y && edge(&c.toks[x]) {
            x += 1;
        }
        let run = &c.toks[x..y];
        let odd: Vec<usize> = (0..run.len())
            .filter(|k| run[*k].kind != Kind::Word)
            .collect();
        // "$ometime$", "unde$tood".
        if (2..=5).contains(&run.len())
            && odd.len() >= 2
            && odd.iter().all(|k| run[*k].text == "$")
            && run.iter().all(|t| t.kind != Kind::Word || t.lowercase())
        {
            let word: String = run
                .iter()
                .map(|t| if t.text == "$" { "s" } else { t.text.as_str() })
                .collect();
            if word.chars().count() >= 5 && c.lex.get(&word).is_some_and(|e| e.rank <= 6) {
                c.push(
                    "spelling",
                    Span::new(run[0].start, run[run.len() - 1].end),
                    LintKind::Spelling,
                    format!("\"$\" is typed into the word \"{word}\"."),
                    vec![Suggestion::ReplaceWith(chars(&word))],
                );
            }
        }
        if (2..=3).contains(&run.len()) && odd.len() == 1 && run[odd[0]].text.chars().count() == 1 {
            let k = odd[0];
            let ch = run[k].text.chars().next().unwrap_or(' ');
            let join = |mid: &str| {
                run.iter()
                    .enumerate()
                    .map(|(j, t)| if j == k { mid } else { t.text.as_str() })
                    .collect::<String>()
            };
            let swap = match ch {
                '$' | '5' => "s",
                '0' => "o",
                '1' => "l",
                '3' => "e",
                _ => "",
            };
            let inside = k > 0 && k + 1 < run.len();
            if (ch == '$' || ch.is_ascii_digit() && (inside || k == 0 && swap == "o"))
                && run.iter().all(|t| t.text.is_ascii())
            {
                let fixed = [join(swap), join("")].into_iter().find(|w| {
                    w.chars().count() >= 4
                        && c.lex.find(w).is_some_and(|e| e.rank <= 6)
                        && w.chars().all(char::is_alphabetic)
                });
                if let Some(word) = fixed {
                    let span = Span::new(run[0].start, run[run.len() - 1].end);
                    let m = format!("\"{}\" is typed into the word \"{word}\".", ch);
                    c.push(
                        "spelling",
                        span,
                        LintKind::Spelling,
                        m,
                        vec![Suggestion::ReplaceWith(chars(&word))],
                    );
                }
            }
        }
        a = b;
    }
}

fn introductions(c: &mut Ctx) {
    for i in 0..c.toks.len() {
        if !c.toks[i].starts || c.word(i).is_none() {
            continue;
        }
        for (phrase, always) in INTRODUCTIONS {
            let words: Vec<&str> = phrase.split(' ').collect();
            let fits = words.iter().enumerate().all(|(k, w)| {
                c.word(i + k)
                    .is_some_and(|t| t.lower == *w && (k == 0 || t.spaced && !t.starts))
            });
            let last = i + words.len() - 1;
            if !fits {
                continue;
            }
            let Some(n) = c.next(last) else { continue };
            if n.breaks > 0 || !(*always || n.one_of(AFTER_INTRODUCTION)) {
                continue;
            }
            // The last word carries the comma, so a capital for the first can be reported too.
            let span = Span::new(c.toks[last].start, c.toks[last].end);
            c.push(
                "introductory_comma",
                span,
                LintKind::Punctuation,
                format!("A comma follows \"{phrase}\" at the start of a sentence."),
                vec![Suggestion::InsertAfter(vec![','])],
            );
            break;
        }
    }
}

/// "i.e" without its second period, and "22th".
fn abbreviations(c: &mut Ctx, src: &[char]) {
    let word = |i: usize| src.get(i).is_some_and(|ch| ch.is_alphanumeric());
    let mut i = 0;
    while i < src.len() {
        if i > 0 && (word(i - 1) || src[i - 1] == '.') {
            i += 1;
            continue;
        }
        let rest = &src[i..];
        if rest.len() >= 3
            && rest[..3] == ['e', 't', 'c']
            && !word(i + 3)
            && src.get(i + 3) != Some(&'.')
        {
            c.push(
                "spelling",
                Span::new(i, i + 3),
                LintKind::Punctuation,
                "\"etc.\" is an abbreviation and ends with a period.".into(),
                vec![Suggestion::ReplaceWith(chars("etc."))],
            );
            i += 3;
            continue;
        }
        let abbr = [("i.e", "i.e."), ("e.g", "e.g.")]
            .into_iter()
            .find(|(a, _)| {
                rest.len() >= 3
                    && rest[..3]
                        .iter()
                        .zip(a.chars())
                        .all(|(x, y)| x.to_ascii_lowercase() == y)
            });
        if let Some((_, to)) = abbr
            && !word(i + 3)
            && src.get(i + 3) != Some(&'.')
        {
            c.push(
                "spelling",
                Span::new(i, i + 3),
                LintKind::Punctuation,
                format!("\"{to}\" is written with two periods."),
                vec![Suggestion::replace_with_match_case(
                    chars(to),
                    &src[i..i + 3],
                )],
            );
            i += 3;
            continue;
        }
        let digits = rest.iter().take_while(|ch| ch.is_ascii_digit()).count();
        if (1..=4).contains(&digits) && rest.len() >= digits + 2 && !word(i + digits + 2) {
            let suffix: String = rest[digits..digits + 2].iter().collect();
            let n: u32 = rest[..digits]
                .iter()
                .collect::<String>()
                .parse()
                .unwrap_or(0);
            let right = match (n % 100, n % 10) {
                (11..=13, _) => "th",
                (_, 1) => "st",
                (_, 2) => "nd",
                (_, 3) => "rd",
                _ => "th",
            };
            if ["st", "nd", "rd", "th"].contains(&suffix.as_str()) && suffix != right {
                let to = format!("{n}{right}");
                c.push(
                    "spelling",
                    Span::new(i, i + digits + 2),
                    LintKind::Spelling,
                    format!("The ordinal is written \"{to}\"."),
                    vec![Suggestion::ReplaceWith(chars(&to))],
                );
            }
        }
        i += digits.max(1);
    }
}

fn spacing(c: &mut Ctx, src: &[char]) {
    for i in 1..c.toks.len() {
        let (a, b) = (&c.toks[i - 1], &c.toks[i]);
        let gap = Span::new(a.end, b.start);
        let words = |t: &Tok| t.kind == Kind::Word && !t.techy;
        if b.breaks > 0 {
            continue;
        }
        let glued_next = c.toks.get(i + 1).is_some_and(|n| !n.spaced);
        if words(a)
            && b.spaced
            && b.kind == Kind::Punct
            && ",.;:!?".contains(b.text.as_str())
            && !glued_next
            && src[gap.start..gap.end].iter().all(|c| *c == ' ')
        {
            c.push(
                "spacing",
                gap,
                LintKind::Formatting,
                format!("No space goes before \"{}\".", b.text),
                vec![Suggestion::Remove],
            );
        } else if words(a) && words(b) && gap.len() == 2 && src[gap.start..gap.end] == [' ', ' '] {
            c.push(
                "spacing",
                gap,
                LintKind::Formatting,
                "Two spaces between words.".into(),
                vec![Suggestion::ReplaceWith(vec![' '])],
            );
        } else if i >= 2
            && a.kind == Kind::Punct
            && ",;".contains(a.text.as_str())
            && !a.spaced
            && !b.spaced
            && words(b)
            && words(&c.toks[i - 2])
            && b.text.chars().count() > 1
            && c.toks[i - 2].text.chars().count() > 1
        {
            c.push(
                "spacing",
                Span::new(a.start, a.end),
                LintKind::Formatting,
                format!("A space goes after \"{}\".", a.text),
                vec![Suggestion::InsertAfter(vec![' '])],
            );
        }
    }
}

fn sentence_length(c: &mut Ctx) {
    let mut i = 0;
    while i < c.toks.len() {
        let end = (i + 1..c.toks.len())
            .find(|k| c.toks[*k].starts)
            .unwrap_or(c.toks.len());
        let words = c.toks[i..end]
            .iter()
            .filter(|t| t.kind == Kind::Word)
            .count();
        if words > 40 {
            c.push(
                "sentence_length",
                Span::new(c.toks[i].start, c.toks[end - 1].end),
                LintKind::Readability,
                format!("This sentence has {words} words; consider splitting it."),
                Vec::new(),
            );
        }
        i = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(&'static str, String, String)> {
        let src: Vec<char> = text.chars().collect();
        Linter::new(Dialect::American)
            .lint_tagged(&src)
            .into_iter()
            .map(|(rule, l)| {
                let mut fixed = src.clone();
                if let Some(s) = l.suggestions.first() {
                    s.apply(l.span, &mut fixed);
                }
                (rule, l.get_str(&src), fixed.into_iter().collect())
            })
            .collect()
    }

    fn rules(text: &str) -> Vec<&'static str> {
        found(text).into_iter().map(|f| f.0).collect()
    }

    #[test]
    fn finds_and_fixes_english_mistakes() {
        for (text, rule, fixed) in [
            ("This is the sistem.", "spelling", "This is the system."),
            (
                "We write the the report.",
                "repeated_word",
                "We write the report.",
            ),
            ("This is an test.", "a_an", "This is a test."),
            (
                "They treat there employees well.",
                "confusion",
                "They treat their employees well.",
            ),
            (
                "It is opening it's mouth again.",
                "confusion",
                "It is opening its mouth again.",
            ),
            (
                "We think every one knows that.",
                "split_word",
                "We think everyone knows that.",
            ),
            (
                "We shipped it over night.",
                "split_word",
                "We shipped it overnight.",
            ),
            (
                "We bought paper, pens, etc and left.",
                "spelling",
                "We bought paper, pens, etc. and left.",
            ),
            ("Hi I´m from Brazil.", "contraction", "Hi I'm from Brazil."),
            (
                "We met on November 22th 2005.",
                "spelling",
                "We met on November 22nd 2005.",
            ),
            (
                "Use a tool, i.e a hammer.",
                "spelling",
                "Use a tool, i.e. a hammer.",
            ),
            (
                "It is one that s just for you.",
                "contraction",
                "It is one that's just for you.",
            ),
            (
                "We left at mid day on Friday.",
                "split_word",
                "We left at midday on Friday.",
            ),
            (
                "The path goes up hill from here.",
                "split_word",
                "The path goes uphill from here.",
            ),
            (
                "It will be good situation.",
                "article",
                "It will be a good situation.",
            ),
            (
                "We did it for the these reasons.",
                "article",
                "We did it for these reasons.",
            ),
            (
                "The result is not same.",
                "article",
                "The result is not the same.",
            ),
            (
                "We waited for long time.",
                "article",
                "We waited for a long time.",
            ),
            (
                "The dog wagged it's tail.",
                "confusion",
                "The dog wagged its tail.",
            ),
            (
                "They sold there house.",
                "confusion",
                "They sold their house.",
            ),
            (
                "Have you every traveled before?",
                "confusion",
                "Have you ever traveled before?",
            ),
            ("I want too go home.", "confusion", "I want to go home."),
            ("Skip te rest of it.", "confusion", "Skip the rest of it."),
            (
                "They live south of the boarder with Mexico.",
                "confusion",
                "They live south of the border with Mexico.",
            ),
            (
                "We went to McDonalds yesterday.",
                "contraction",
                "We went to McDonald's yesterday.",
            ),
            (
                "The scraping would causes heat.",
                "verb_form",
                "The scraping would cause heat.",
            ),
            (
                "It may cause a slow movements.",
                "noun_number",
                "It may cause a slow movement.",
            ),
            (
                "We hired many new employee every year.",
                "noun_number",
                "We hired many new employees every year.",
            ),
            (
                "When you are successful you will have a reason.",
                "comma",
                "When you are successful, you will have a reason.",
            ),
            ("Yes they do.", "introductory_comma", "Yes, they do."),
            (
                "Tell me what r the rules.",
                "informal",
                "Tell me what are the rules.",
            ),
            (
                "Go to the back fo the bird.",
                "spelling",
                "Go to the back of the bird.",
            ),
            (
                "Hope it helps $ometime$.",
                "spelling",
                "Hope it helps sometimes.",
            ),
            ("It took a hour.", "a_an", "It took an hour."),
            (
                "She is an university student.",
                "a_an",
                "She is a university student.",
            ),
            (
                "He go to school every day.",
                "agreement",
                "He goes to school every day.",
            ),
            ("They was late again.", "agreement", "They were late again."),
            (
                "The students is ready.",
                "agreement",
                "The students are ready.",
            ),
            ("My friend have a car.", "agreement", "My friend has a car."),
            ("I can not went there.", "verb_form", "I can not go there."),
            ("She didn't went home.", "verb_form", "She didn't go home."),
            ("He does not likes it.", "verb_form", "He does not like it."),
            (
                "We have went there twice.",
                "verb_form",
                "We have gone there twice.",
            ),
            ("You must to finish it.", "verb_form", "You must finish it."),
            ("I am agree with you.", "verb_form", "I agree with you."),
            ("I want to went home.", "verb_form", "I want to go home."),
            (
                "There are many reason for it.",
                "noun_number",
                "There are many reasons for it.",
            ),
            ("He gave me an advice.", "noun_number", "He gave me advice."),
            (
                "We need more informations.",
                "spelling",
                "We need more information.",
            ),
            (
                "How much people came?",
                "noun_number",
                "How many people came?",
            ),
            ("This is more better.", "comparison", "This is better."),
            ("Its a good idea.", "confusion", "It's a good idea."),
            (
                "It is better then before.",
                "confusion",
                "It is better than before.",
            ),
            ("I should of known.", "confusion", "I should have known."),
            ("I did it by my self.", "split_word", "I did it by myself."),
            (
                "For example we can walk.",
                "introductory_comma",
                "For example, we can walk.",
            ),
            ("We met on monday.", "capitalization", "We met on Monday."),
            ("So i left early.", "capitalization", "So I left early."),
            ("I dont know.", "contraction", "I don't know."),
            (
                "It works. then it stops.",
                "sentence_capitalization",
                "It works. Then it stops.",
            ),
            ("Wait , what?", "spacing", "Wait, what?"),
            ("The colour is nice.", "dialect", "The color is nice."),
            (
                "The firm takes it's name from him.",
                "confusion",
                "The firm takes its name from him.",
            ),
            (
                "They are happy with there service.",
                "confusion",
                "They are happy with their service.",
            ),
            (
                "Lets call the office.",
                "confusion",
                "Let's call the office.",
            ),
            (
                "We were over charged again.",
                "split_word",
                "We were overcharged again.",
            ),
            (
                "I could lost my keys.",
                "verb_form",
                "I could lose my keys.",
            ),
            (
                "The picture will be took soon.",
                "verb_form",
                "The picture will be taken soon.",
            ),
            (
                "People is waiting outside.",
                "confusion",
                "People are waiting outside.",
            ),
            (
                "It was one of the major hospital there.",
                "noun_number",
                "It was one of the major hospitals there.",
            ),
            ("We doens't know.", "spelling", "We doesn't know."),
            (
                "Its simply amazing here.",
                "confusion",
                "It's simply amazing here.",
            ),
            (
                "Thanks for you cooperation.",
                "confusion",
                "Thanks for your cooperation.",
            ),
            (
                "They where late again.",
                "confusion",
                "They were late again.",
            ),
            (
                "It is lighter then the others.",
                "confusion",
                "It is lighter than the others.",
            ),
            (
                "What is my cats name.",
                "contraction",
                "What is my cat's name.",
            ),
            (
                "We open on these day's.",
                "contraction",
                "We open on these days.",
            ),
            (
                "I dis agreed with him.",
                "split_word",
                "I disagreed with him.",
            ),
            (
                "I am gonna leave now.",
                "informal",
                "I am going to leave now.",
            ),
            (
                "The price was lo9nger than that.",
                "spelling",
                "The price was longer than that.",
            ),
            (
                "It is cheap in summer but they still wait.",
                "comma",
                "It is cheap in summer, but they still wait.",
            ),
            (
                "In a market economy the price reflects it.",
                "comma",
                "In a market economy, the price reflects it.",
            ),
            (
                "If you want a new product we can make it.",
                "comma",
                "If you want a new product, we can make it.",
            ),
            (
                "I went to Houson last year.",
                "spelling",
                "I went to Houston last year.",
            ),
            (
                "THIS IS REALY GOOD NEWS.",
                "spelling",
                "THIS IS REALLY GOOD NEWS.",
            ),
        ] {
            let f = found(text);
            assert_eq!(f.len(), 1, "{text}: {f:?}");
            assert_eq!((f[0].0, f[0].2.as_str()), (rule, fixed), "{text}: {f:?}");
        }
    }

    #[test]
    fn leaves_correct_english_alone() {
        for text in [
            "Does he go to school? I suggest he go now. Let it go.",
            "The number of students is growing, and the police are here.",
            "One of the students is ready. The news is good.",
            "I have had it. I think that that is fine. What it is is a test.",
            "He can't have gone. She will not go. They did not see it.",
            "It's its own thing. Your welcome party was great. Their car is there.",
            "We use Kubernetes, GitHub and iPhone apps via https://example.com/a_b.",
            "An hour ago an MBA student met a European at a university.",
            "More people came than before; then they left. It is more than enough.",
            "There are many time zones, two bedroom doors and a sports car.",
            "The file config.yaml sets max_retries=3 for user@example.com.",
            "Mr. Smith arrived at 5 p.m. and left. e.g. this is fine.",
            "I saw him do it. I have to go. We want to see the saw.",
            "To many people this is new. Any more questions?",
            "However you look at it, the result is the same.",
            "He said it's fine. We went there last year. I think it's time to go.",
            "All three report with the same types. These run nightly.",
            "We check it on a day to day basis. Do whatever you can to help.",
            "Linda Bilmes met Joan Woodson at NASA. The API returns JSON over HTTPS.",
            "It was sooo good. The vi build is small, and gzipped it is smaller.",
            "The number of people is growing. Helping people is good.",
            "It's time for you guys to go. I saw nothing but trees. Not only cheap but also good.",
            "Its main purpose is clear. Your new car is here. They know where we stand.",
            "After finding the car I wanted they left. If you give the dog the bone it sleeps.",
            "We sell them in the US only.\nUpdates come out every week",
            "It is the same thing for a same-sex couple. A lot of people have good weather and great fun.",
            "We go there today. He put it in there somewhere. I think it's time. After it's done we leave.",
            "Will prices rise? Should prices rise, we sell. The Kennedys were here with Warren Jeffs today.",
            "Every used car was sold. We have every reason to stay. It's what makes us happy.",
            "It was too much to ask. They want to go, too. A few years ago it grew.",
            "Yes or no? No one came. Second place is fine. Besides the obvious spots we saw two more.",
            "The 1st, 2nd, 3rd, 11th, 12th, 13th, 21st, 22nd and 101st items, i.e. all of them, e.g. this.",
            "The tool is open source, free software in the public domain. It runs in real time.",
            "Every one of them came. We went to there today, etc. They etch glass. Go there people say.",
            "- lowercase list item\n- another one\n\nshort heading\n",
        ] {
            assert_eq!(found(text), vec![], "{text}");
        }
    }

    #[test]
    fn rules_and_settings() {
        assert!(is_word(&chars("Test")) && is_word(&chars("english")) && !is_word(&chars("xong")));
        assert!(is_word(&chars("principle's")) && is_word(&chars("teachers’")));
        assert_eq!(Linter::rules().len(), RULES.len());
        let src = chars("The colour of the organisation.");
        assert_eq!(Linter::new(Dialect::British).lint_tagged(&src).len(), 0);
        assert_eq!(Linter::new(Dialect::American).lint_tagged(&src).len(), 2);
        let l = Linter::new(Dialect::American)
            .disable("dialect")
            .disable("no_such_rule");
        assert_eq!(l.lint_tagged(&src).len(), 0);
        assert_eq!(rules("teh ZZZ is a `x`"), ["spelling"]);
    }
}
