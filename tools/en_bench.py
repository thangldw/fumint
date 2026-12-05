#!/usr/bin/env python3
"""Measure English checking against public corpora.

    tools/en_bench.py FUMINT_BINARY jfleg DIR/dev/dev      # JFLEG: .src and .ref0-3
    tools/en_bench.py FUMINT_BINARY ud FILE.conllu ...     # UD treebank with Typo=Yes
    ... --detect     # let Fumint decide per sentence whether it is English (default: --lang=en)

JFLEG (https://github.com/keisks/jfleg) has four fluent rewrites of each learner sentence.
A flagged token is correct when at least one rewrite changes it (or inserts next to it) and
wrong when all four keep it; recall is over the tokens that at least three rewrites change.
"Fix" applies the first suggestion of every finding and counts the sentences that moved
towards or away from their nearest rewrite.

UD English treebanks mark misspelled tokens with `Typo=Yes` and `CorrectForm=`. A typo counts
as caught when a finding of at most five tokens touches it. Everything
flagged elsewhere is reported per 1,000 tokens: the text is not error-free, so this is an
upper bound on false alarms, comparable between two checkers on the same file.

The corpora are used for measurement only and are not part of this repository.
"""

import difflib
import json
import subprocess
import sys
import tempfile
from collections import Counter

NO_SPACE_BEFORE = {".", ",", "!", "?", ";", ":", ")", "]", "%", "'s", "n't", "'re", "'ve", "'m", "'ll", "'d", "''", "..."}
NO_SPACE_AFTER = {"(", "[", "$", "``"}


def detok(tokens):
    """Join tokens into running text; returns (text, [(start, end)] per token)."""
    out, spans, pos, open_quote, glue = [], [], 0, False, True
    for t in tokens:
        closing = t == '"' and open_quote
        if not (glue or t in NO_SPACE_BEFORE or closing):
            out.append(" ")
            pos += 1
        shown = '"' if t in ("``", "''") else t
        spans.append((pos, pos + len(shown)))
        out.append(shown)
        pos += len(shown)
        glue = t in NO_SPACE_AFTER or (t == '"' and not open_quote)
        if t == '"':
            open_quote = not open_quote
    return "".join(out), spans


def run(binary, lines, extra=()):
    """Findings per line: [(start, end, rule, kind, [suggestion dicts])], offsets in the line."""
    # --detect: no --lang, and every sentence a paragraph of its own, as in a real document.
    detect = "--detect" in extra
    extra = [a for a in extra if a != "--detect"]
    gap = 2 if detect else 1
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False, encoding="utf-8") as f:
        f.write(("\n" * gap).join(lines) + "\n")
        path = f.name
    lang = [] if detect else ["--lang=en"]
    cmd = [binary, *lang, "--plain", "--no-config", "--format=json", *extra, path]
    out = subprocess.run(cmd, capture_output=True, text=True).stdout
    starts, pos = [], 0
    for line in lines:
        starts.append(pos)
        pos += len(line) + gap
    found = [[] for _ in lines]
    for f in json.loads(out):
        i = (f["line"] - 1) // gap
        found[i].append((f["start"] - starts[i], f["end"] - starts[i], f["rule"], f["kind"], f["suggestions"]))
    return found


def tokens_of(span, spans):
    """Indices of the tokens a finding touches; an empty or blank span belongs to the next token."""
    s, e = span
    hit = [i for i, (a, b) in enumerate(spans) if a < e and s < b]
    if not hit:
        hit = [i for i, (a, _) in enumerate(spans) if a >= s][:1] or [len(spans) - 1]
    return hit


def apply_first(text, found):
    for s, e, _, _, sugg in sorted(found, key=lambda f: -f[0]):
        if not sugg:
            continue
        g = sugg[0]
        if g["kind"] == "replace":
            text = text[:s] + g["text"] + text[e:]
        elif g["kind"] == "remove":
            text = text[:s] + text[e:]
        else:
            text = text[:e] + g["text"] + text[e:]
    return text


def distance(a, b):
    m = difflib.SequenceMatcher(None, a, b, autojunk=False)
    return sum(max(i2 - i1, j2 - j1) for op, i1, i2, j1, j2 in m.get_opcodes() if op != "equal")


def jfleg(binary, prefix, extra):
    src = [l.split() for l in open(prefix + ".src", encoding="utf-8")]
    refs = [[l.split() for l in open(f"{prefix}.ref{r}", encoding="utf-8")] for r in range(4)]
    texts = [detok(s) for s in src]
    found = run(binary, [t for t, _ in texts], extra)
    tp = fp = gold = hit = 0
    by_rule = Counter()
    better = worse = 0
    for i, s in enumerate(src):
        changed = [0] * len(s)
        for r in refs:
            m = difflib.SequenceMatcher(None, s, r[i], autojunk=False)
            touched = set()
            for op, i1, i2, _, _ in m.get_opcodes():
                if op == "equal":
                    continue
                touched.update(range(i1, i2) if i2 > i1 else (i1 - 1, i1))
            for j in touched:
                if 0 <= j < len(s):
                    changed[j] += 1
        text, spans = texts[i]
        flagged = set()
        for f in found[i]:
            ts = tokens_of(f[:2], spans)
            ok = any(changed[j] for j in ts)
            by_rule[(f[2], ok)] += 1
            tp, fp = tp + ok, fp + (not ok)
            flagged.update(ts)
        strong = [j for j, c in enumerate(changed) if c >= 3]
        gold += len(strong)
        hit += sum(j in flagged for j in strong)
        fixed = apply_first(text, found[i])
        if fixed != text:
            ref_texts = [detok(r[i])[0].split() for r in refs]
            before = min(distance(text.split(), r) for r in ref_texts)
            after = min(distance(fixed.split(), r) for r in ref_texts)
            better, worse = better + (after < before), worse + (after > before)
    p = tp / max(tp + fp, 1)
    r = hit / max(gold, 1)
    f05 = 1.25 * p * r / max(0.25 * p + r, 1e-9)
    print(f"sentences {len(src)}  findings {tp + fp}  precision {p:.3f}  recall {r:.3f} ({hit}/{gold})  F0.5 {f05:.3f}")
    print(f"fix: {better} sentences closer to a rewrite, {worse} further")
    rules = sorted({k[0] for k in by_rule}, key=lambda k: -(by_rule[(k, True)] + by_rule[(k, False)]))
    for k in rules[:40]:
        print(f"  {k:32} ok {by_rule[(k, True)]:5}  wrong {by_rule[(k, False)]:5}")


def ud(binary, paths, extra):
    sents = []
    for path in paths:
        text, toks, skip_until = None, [], 0
        for line in open(path, encoding="utf-8"):
            line = line.rstrip("\n")
            if line.startswith("# text = "):
                text = line[9:]
            elif not line:
                if text is not None:
                    sents.append((text, toks))
                text, toks, skip_until = None, [], 0
            elif not line.startswith("#"):
                c = line.split("\t")
                if "." in c[0]:
                    continue
                typo = "Typo=Yes" in c[5]
                correct = next((m[12:] for m in c[9].split("|") if m.startswith("CorrectForm=")), None)
                if "-" in c[0]:
                    skip_until = int(c[0].split("-")[1])
                    toks.append([c[1], False, correct])
                elif int(c[0]) <= skip_until:
                    toks[-1][1] = toks[-1][1] or typo
                else:
                    toks.append([c[1], typo, correct])
    lines, spans = [], []
    for text, toks in sents:
        pos, sp = 0, []
        for form, _, _ in toks:
            at = text.find(form, pos)
            if at < 0:
                at = pos
            sp.append((at, at + len(form)))
            pos = at + len(form)
        lines.append(text)
        spans.append(sp)
    found = run(binary, lines, extra)
    typos = caught = first = top3 = with_form = offered = other = n = 0
    by_rule = Counter()
    for (text, toks), sp, fs in zip(sents, spans, found):
        n += len(toks)
        flagged = {}
        for f in fs:
            hit = tokens_of(f[:2], sp)
            # A finding about the whole sentence (its length) does not point at a word.
            if len(hit) > 5:
                continue
            for j in hit:
                flagged.setdefault(j, []).append(f)
        for j, (form, typo, correct) in enumerate(toks):
            if not typo:
                continue
            typos += 1
            caught += j in flagged
            if correct and correct.lower() != form.lower():
                with_form += 1
                sugg = [g["text"] for f in flagged.get(j, []) if f[:2] == sp[j] for g in f[4]]
                offered += bool(sugg)
                first += sugg[:1] == [correct]
                top3 += correct in sugg[:3]
        for f in fs:
            if not any(toks[j][1] for j in tokens_of(f[:2], sp)):
                other += 1
                by_rule[f[2]] += 1
    print(f"sentences {len(sents)}  tokens {n}  typos {typos}  caught {caught} ({caught / max(typos, 1):.3f})")
    print(f"correction of {with_form} typos with a known form: first {first / max(with_form, 1):.3f}  top-3 {top3 / max(with_form, 1):.3f}")
    print(f"  suggestions offered for {offered}: first is right in {first / max(offered, 1):.3f}, one of three in {top3 / max(offered, 1):.3f}")
    print(f"findings elsewhere: {other} ({1000 * other / max(n, 1):.1f} per 1,000 tokens)")
    for k, v in by_rule.most_common(25):
        print(f"  {k:32} {v:5}")


if __name__ == "__main__":
    binary, mode, *rest = sys.argv[1:]
    extra = [a for a in rest if a.startswith("--")]
    rest = [a for a in rest if not a.startswith("--")]
    if mode == "jfleg":
        jfleg(binary, rest[0], extra)
    else:
        ud(binary, rest, extra)
