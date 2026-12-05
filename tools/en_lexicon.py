#!/usr/bin/env python3
"""Build the English lexicon in src/en/ from the English Speller Database (SCOWL).

    git clone https://github.com/en-wl/wordlist
    tools/en_lexicon.py wordlist/data src/en

Reads `scowl-pre.txt` and the merge files next to it, keeps the words of size 70 and below
(the "large" spell-checking size), adds the words of `tools/en_extra.txt`, and writes:

    words.txt      one word per line, sorted by bytes: WORD <tab> FLAGS RANK [@REGIONS]
    irregular.txt  verbs with an irregular past tense or past participle, nouns whose plural
                   is not formed with -s, and adjectives compared irregularly

FLAGS  n noun  p plural  v verb base  d past  k past participle  g -ing  s third person
       j adjective  c comparative  u superlative  r adverb  o function word, interjection
       a abbreviation  m mass noun (its plural is not in use)  ? no part of speech recorded
       i noun that the books write with a determiner in the singular ("a situation")
       V a variant or uncommon form: accepted, never suggested
RANK   0 (most common) to 9 (least); see below
REGIONS  the spellings the word belongs to, from A American, B British, Z British with
       -ize, C Canadian, D Australian; absent when it is good everywhere

The word list is distributed under the ESDB licence; see src/en/LICENSE-wordlist.

SCOWL sorts words into five sizes only, which is too coarse to choose between "the" and
"tee" as the correction of "teh". With a third argument, a directory of plain-text files,
words are ranked by how often they occur there: 0 for 1,000 or more per million words, then
300, 100, 30 and 10 for ranks 1 to 4. Words seen less often, or not at all, are ranked 5 to
9 by their SCOWL size. The committed list was built from twenty public-domain novels of
Project Gutenberg (ebooks 11, 35, 36, 55, 74, 76, 84, 98, 120, 158, 174, 215, 345, 768,
1260, 1342, 1400, 1661, 2701 and 4300); only the counts are used.

    tools/en_lexicon.py wordlist/data src/en books/
"""

import os
import re
import sys
from collections import defaultdict

MAX_SIZE = 70
RANK = {35: 5, 40: 6, 50: 7, 55: 8, 60: 8, 65: 9, 70: 9}
BANDS = [1000, 300, 100, 30, 10]
VARIANT = re.compile(r"^(?:[ABZCD_][.=?v~V\-@x]?(?: |$))+(?:\{\d+\} ?)?$|^\+$")
LEMMA = re.compile(r"^(?P<word>.+?)(?: <(?P<pos>[a-z_]*)(?:/(?P<cls>[^>]*))?>)?(?: \{[^}]*\})?(?: \((?P<usage>[^)]*)\))?$")
ACCEPT_LEVEL = set(" .=?v~V")
MERGE_FILES = ["basic", "coca", "coca_llm", "extra", "hacker", "signature"]
SKIP_POS = {"pre", "suf", "wp", "we", "x"}
ALL = "ABZCD"


def split_top(s, sep):
    out, depth, cur = [], 0, ""
    i = 0
    while i < len(s):
        if s[i] == "(":
            depth += 1
        elif s[i] == ")":
            depth -= 1
        if depth == 0 and s.startswith(sep, i):
            out.append(cur)
            cur = ""
            i += len(sep)
            continue
        cur += s[i]
        i += 1
    out.append(cur)
    return out


def annotated(word):
    """(word, annotation) with a trailing annotation mark removed."""
    word = word.strip().rstrip("†")
    if len(word) > 1 and word[-1] in "*-@~!":
        return word[:-1], word[-1]
    return word, ""


def options(entry):
    """[(word, annotation, level)] for one derived entry."""
    entry = entry.strip()
    if entry in ("-", "", "*"):
        return []
    if not entry.startswith("("):
        return [(*annotated(entry), " ")]
    out = []
    for alt in entry[1:-1].split("|"):
        alt, level = alt.strip(), " "
        if ": " in alt:
            info, alt = alt.split(": ", 1)
            level = info.strip()[-1:] if info.strip()[-1:] in ".=?v~V-@x" else " "
        out.append((*annotated(alt), level))
    return out


def slots(pos, n):
    if pos == "v":
        return {3: ["dk", "g", "s"], 4: ["d", "k", "g", "s"], 8: ["d", "d", "k", "g", "s", "s", "s", "s"]}.get(n)
    if pos in ("n_v", "m"):
        return {3: ["dk", "g", "ps"], 4: ["d", "k", "g", "ps"]}.get(n)
    if pos == "n":
        return ["p"] * n
    if pos in ("aj", "av", "a", "aj_av"):
        return ["c", "u"][:n] if n <= 2 else None
    return ["o"] * n


BASE = {"n": "n", "v": "v", "n_v": "nv", "m": "nv", "aj": "j", "av": "r", "a": "jr", "aj_av": "jr", "abbr": "a"}


class Lexicon:
    def __init__(self):
        self.flags = defaultdict(set)
        self.rank = {}
        self.regions = defaultdict(set)
        self.verbs = defaultdict(lambda: [None, None])
        self.plurals = {}
        self.degrees = {}
        self.unused_plural = set()
        self.has_plural = set()

    def add(self, word, flags, rank, regions, variant):
        if " " in word or not word or not any(c.isalpha() for c in word):
            return
        self.flags[word].update(flags)
        was = self.rank.get(word)
        # A word is a variant only if every occurrence of it is one.
        self.rank[word] = min(was, (rank, variant)) if was else (rank, variant)
        self.regions[word].update(regions)

    def group(self, lines, excluded):
        codes = set()
        parsed = []
        lemma = None
        for line in lines:
            line = re.split(r" #", line)[0].rstrip()
            parts = line.split(": ", 1)
            if len(parts) < 2:
                continue
            size = int(re.match(r"\d+", parts[0]).group()) if re.match(r"\d+", parts[0]) else None
            rest = parts[1]
            variant = None
            head = rest.split(": ", 1)
            if len(head) == 2 and VARIANT.match(head[0]):
                variant, rest = head
            bits = rest.split(": ", 1)
            m = LEMMA.match(bits[0])
            if not m or size is None:
                continue
            word, pos = m.group("word"), m.group("pos")
            if word == "-":
                word, lemma_annot = None, ""
                is_lemma = False
            else:
                if len(word) > 1 and word[0] in "-@!" and not word[1:2] == "-":
                    lemma_annot, word = word[0], word[1:]
                else:
                    lemma_annot = ""
                word, a = annotated(word)
                lemma_annot += a
                lemma, is_lemma = word, True
            region = {}
            if variant and variant != "+":
                for code in re.findall(r"[ABZCD_][.=?v~V\-@x]?", variant):
                    region[code[0]] = code[1:] or " "
                codes.update(region)
            parsed.append([size, region, word, pos, lemma_annot, is_lemma, bits[1] if len(bits) > 1 else "", m.group("usage") or ""])
        # "-" stands for the lemma of the group: the one with the same spelling codes when the
        # group holds several ("organize" and "organise"), wherever in the group it is.
        lemmas = [(frozenset(p[1]), p[2]) for p in parsed if p[5]]
        for p in parsed:
            if p[2] is None and lemmas:
                same = [w for codes, w in lemmas if codes == frozenset(p[1])]
                overlap = [w for codes, w in lemmas if codes & frozenset(p[1])]
                p[2] = (same or overlap or [lemmas[0][1]])[0]
        # A verb whose participle is listed apart from its past tense ("went, going, goes" and
        # then "-, gone, -, -") has no shared past form.
        split_participle = set()
        for size, _, word, pos, _, _, derived, _ in parsed:
            entries = [options(e) for e in split_top(derived, ", ")] if derived else []
            if pos in ("v", "n_v", "m") and len(entries) == 4 and size <= MAX_SIZE:
                if any(a == "" and lv in " .=" for _, a, lv in entries[1]):
                    split_participle.add((word, pos))
        for size, region, word, pos, lemma_annot, is_lemma, derived, usage in parsed:
            if word is None or pos in SKIP_POS or (word, pos) in excluded:
                continue
            ok = {c: lv for c, lv in region.items() if lv in ACCEPT_LEVEL}
            if region and not ok:
                continue
            if not region or "_" in region:
                regions, variant_level = set(ALL), region.get("_", " ") not in " .="
            else:
                regions = set(ok)
                if "B" in ok and "Z" not in codes:
                    regions.add("Z")
                if "Z" in regions and "C" not in codes:
                    regions.add("C")
                if "B" in ok and "D" not in codes:
                    regions.add("D")
                variant_level = all(lv not in " .=" for lv in ok.values())
            entries = [options(e) for e in split_top(derived, ", ")] if derived else []
            possessive = lambda w: w.endswith(("'s", "s'", "’s"))
            entries = [e for e in entries if not any(possessive(w) for w, _, _ in e)] if pos != "pn" else entries
            if derived and pos == "n" and not entries:
                entries = []
            shape = slots(pos, len(entries)) if entries else []
            if size > MAX_SIZE:
                if pos == "n" and any(a in "~!" and a for e in entries for _, a, _ in e):
                    self.unused_plural.add(word)
                continue
            rank = RANK.get(size, 9)
            if is_lemma and "@" not in lemma_annot and "!" not in lemma_annot:
                flags = BASE.get(pos, "o" if pos else "?")
                self.add(word, flags, rank, regions, variant_level or "-" in lemma_annot)
            if shape is None:
                shape = ["?"] * len(entries)
            if (word, pos) in split_participle and shape[:1] == ["dk"]:
                shape = ["d"] + shape[1:]
            for slot, opts in zip(shape, entries):
                for w, annot, level in opts:
                    if annot in ("@", "!") or level not in ACCEPT_LEVEL:
                        continue
                    self.add(w, slot, rank, regions, variant_level or annot == "-" or level in "?v~V")
                    if pos == "n":
                        self.has_plural.add(word)
                    main = annot == "" and level in " .=" and not variant_level
                    if not main:
                        continue
                    if pos in ("v", "n_v", "m"):
                        if "d" in slot and self.verbs[word][0] is None:
                            self.verbs[word][0] = w
                        if "k" in slot and self.verbs[word][1] is None:
                            self.verbs[word][1] = w
                    if pos == "n" and slot == "p":
                        self.has_plural.add(word)
                        self.plurals.setdefault(word, w)
                    if slot in "cu" and pos in ("aj", "a", "aj_av"):
                        self.degrees.setdefault(word, [None, None])["cu".index(slot)] = w

    def read(self, path, excluded=frozenset()):
        lines = []
        for line in open(path, encoding="utf-8"):
            line = line.rstrip("\n")
            if line.startswith("#"):
                continue
            if not line:
                if lines:
                    self.group(lines, excluded)
                lines = []
            else:
                lines.append(line)
        if lines:
            self.group(lines, excluded)


def regular_plural(w):
    if w.endswith("y") and w[-2:-1] not in "aeiou":
        return {w[:-1] + "ies"}
    return {w + "s", w + "es"}


def books_text(directory):
    import glob

    for path in sorted(glob.glob(f"{directory}/*.txt")):
        text = open(path, encoding="utf-8", errors="replace").read()
        # Project Gutenberg wraps each book in its own notices.
        start, end = text.find("*** START OF"), text.find("*** END OF")
        yield text[start if start >= 0 else 0 : end if end >= 0 else len(text)]


DETERMINERS = set(
    "a an the this that my his her its our their your no any some each every one another what "
    "which whose such many".split()
)


def counted(directory, flags):
    """Nouns that the books write with a determiner in the singular ("a situation", never
    "good situation"): at least ten times with one, and at most one time in five without."""
    from collections import Counter

    def noun(w):
        return "n" in flags.get(w, ())

    def adjective(w):
        return "j" in flags.get(w, ())

    def determined(w):
        return w in DETERMINERS or w.endswith("'s")

    having, bare = Counter(), Counter()
    for text in books_text(directory):
        for part in re.split(r"[.!?;:,()\"“”]|\n\s*\n", text):
            words = re.findall(r"[A-Za-z']+", part)
            lower = [w.lower() for w in words]
            for i, w in enumerate(lower):
                if i == 0 or words[i] != w or not noun(w):
                    continue
                if i + 1 < len(lower) and noun(lower[i + 1]):
                    continue
                before = lower[i - 1]
                if determined(before):
                    having[w] += 1
                elif adjective(before) and i >= 2:
                    (having if determined(lower[i - 2]) else bare)[w] += 1
                elif not adjective(before) and not noun(before):
                    bare[w] += 1
    return {w for w, n in having.items() if n >= 10 and bare[w] * 5 <= n + bare[w]}


def frequencies(directory):
    """Occurrences per million words, by exact spelling."""
    from collections import Counter

    exact, total = Counter(), 0
    for text in books_text(directory):
        for w in re.findall(r"[A-Za-z]+(?:'[a-z]+)?", text):
            exact[w] += 1
            total += 1
    scale = 1_000_000 / max(total, 1)
    return {w: n * scale for w, n in exact.items()}


def main(data, out, books=None):
    excluded = set()
    for line in open(f"{data}/exclude", encoding="utf-8"):
        m = re.match(r"^([A-Za-z'-]+) <([a-z_]+)>$", line.strip())
        if m:
            for pos in m.group(2).split("_") + [m.group(2)]:
                excluded.add((m.group(1), pos))
    lex = Lexicon()
    lex.read(f"{data}/scowl-pre.txt", excluded)
    for name in MERGE_FILES:
        lex.read(f"{data}/{name}")
    for w in lex.unused_plural - lex.has_plural:
        if w in lex.flags:
            lex.flags[w].add("m")
    extra = os.path.join(os.path.dirname(os.path.abspath(__file__)), "en_extra.txt")
    for line in open(extra, encoding="utf-8"):
        if line.strip() and not line.startswith("#"):
            word, flags = line.split()
            if word not in lex.flags:
                lex.add(word, flags, 8, set(ALL), False)
    if books:
        exact = frequencies(books)
        for w, (rank, variant) in list(lex.rank.items()):
            # A common word also counts with the capital it has at the start of a sentence,
            # unless that spelling is a word of its own ("english", "English").
            per_million = exact.get(w, 0)
            if w[0].islower() and w.capitalize() not in lex.flags:
                per_million += exact.get(w.capitalize(), 0)
            band = next((i for i, least in enumerate(BANDS) if per_million >= least), rank)
            lex.rank[w] = (min(rank, band), variant)
        for w in counted(books, lex.flags):
            lex.flags[w].add("i")
    order = "npvdkgsjcuroami?"
    with open(f"{out}/words.txt", "w", encoding="utf-8") as f:
        for w in sorted(lex.flags, key=lambda w: w.encode()):
            rank, variant = lex.rank[w]
            flags = "".join(c for c in order if c in lex.flags[w]) + ("V" if variant else "")
            region = "".join(c for c in ALL if c in lex.regions[w])
            f.write(f"{w}\t{flags}{rank}{'' if region == ALL else '@' + region}\n")
    with open(f"{out}/irregular.txt", "w", encoding="utf-8") as f:
        for w in sorted(lex.verbs):
            past, part = lex.verbs[w]
            regular = {w + "ed", w + "d", w[:-1] + "ied", w + w[-1:] + "ed"}
            if past and part and w in lex.flags and (past != part or past not in regular):
                f.write(f"v\t{w}\t{past}\t{part}\n")
        for w in sorted(lex.plurals):
            if lex.plurals[w] not in regular_plural(w) and lex.plurals[w] != w:
                f.write(f"n\t{w}\t{lex.plurals[w]}\n")
        for w in sorted(lex.degrees):
            c, u = lex.degrees[w]
            if c and u and not (c.endswith("er") and u.endswith("est")):
                f.write(f"j\t{w}\t{c}\t{u}\n")
    print(f"{len(lex.flags)} words")


if __name__ == "__main__":
    main(*sys.argv[1:4])
