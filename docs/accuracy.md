# Accuracy

What has been measured, on public corpora.

- [UD Vietnamese-VTB](https://github.com/UniversalDependencies/UD_Vietnamese-VTB) (3,323 news
  sentences, about 70,000 syllables): with the tokenisation-dependent `spacing` rule off,
  50 findings. The spelling findings are real errors in the corpus (`bắc đầu`, `kỹ luật`,
  `chuôt`, lowercase `hà nội`); the rest are document-level consistency rules firing because
  the corpus mixes many articles. With Viet74K loaded, the two dictionary rules add 23 findings,
  nearly all proper names the corpus writes in lowercase.
- [UD Japanese-GSD](https://github.com/UniversalDependencies/UD_Japanese-GSD) (8,100 sentences):
  findings were sampled per rule and the rules corrected (keigo span, `行な` inside `銀行など`,
  single `たり`, comma style). Advice-type rules fire on about 11% of sentences and are therefore
  `info` by default.

- English, measured with `tools/en_bench.py` next to [Harper](https://github.com/Automattic/harper)
  3.2 (which earlier versions of Fumint used for English) on the same input. Sets marked
  "seen" were read while writing the rules; the others were only scored:

  | | Fumint | Harper 3.2 |
  | --- | --- | --- |
  | [JFLEG](https://github.com/keisks/jfleg) test, 747 learner sentences: precision | 0.987 | 0.959 |
  | JFLEG test: recall | 0.345 (741 of 2,146) | 0.341 (731) |
  | JFLEG test: F0.5 | 0.720 | 0.703 |
  | JFLEG test: sentences that `--fix` moves towards / away from a human rewrite | 290 / 30 | 227 / 61 |
  | JFLEG dev, 754 sentences (seen): recall | 0.371 | 0.348 |
  | [UD English-EWT](https://github.com/UniversalDependencies/UD_English-EWT) train and dev, 1,259 tokens marked `Typo` (seen): flagged | 753 | 731 |
  | EWT test, 169 typos (seen in the last round, for the kinds of mistake missed): flagged | 105 | 109 |
  | EWT test, 105 typos with an annotated correction: first suggestion is that correction | 50 | 43 |
  | EWT test: the same, as a share of the suggestions offered | 86% | 69% |
  | EWT test: findings on other tokens, per 1,000 | 24.7 | 61.7 |
  | [UD English-GUM](https://github.com/UniversalDependencies/UD_English-GUM) test, 42 typos: flagged | 11 | 14 |
  | GUM train and dev, 430 typos (a sample of the misses was read): flagged | 97 | 130 |
  | GUM test: findings on other tokens, per 1,000 | 9.7 | 25.8 |

  A flagged token counts as correct when at least one of the four JFLEG rewrites changes it,
  and recall is over the tokens that three of four change. Every misspelled word of JFLEG dev
  is found; what is missed there are words that exist and are wrong where they stand
  (articles, prepositions, tense, word order), which rules reach one pattern at a time. A
  typo counts as flagged when a finding of at most five tokens touches it, so a finding about
  the length of the sentence around it does not. Fumint flags fewer of the marked tokens of
  GUM and of the EWT test set than Harper: most of GUM's are words cut short in transcribed
  speech ("th-", "plo-"), and Fumint takes an unknown capitalized or hyphenated word for a
  name or a coinage unless a known word is one slip away, where Harper reports every unknown
  word and has two and a half times the findings on the rest of the text. In mixed text, 91%
  of the EWT lines are recognised as English on their own; the rest are URLs, names and
  one-word lines, which take the language of the document.

The Vietnamese and Japanese corpora are not labelled error corpora, so those numbers bound
false alarms, not recall.
