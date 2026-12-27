# Rules

`fumint --list-rules` prints this list from the program. Turn a rule off with `--disable=NAME`, in
[`.fumint.toml`](usage.md#project-configuration), or in the settings of each app.

## Vietnamese

No external dictionary: syllable structure is validated by rule.

| name | example |
| --- | --- |
| `nfc` | decomposed diacritics → NFC |
| `tone_style` | mixed `hòa` / `hoà` in one document (`ToneStyle::{Auto, Old, New}`) |
| `tone_placement` | `cuả` → `của` |
| `invalid_tone` | two tone marks; `têt` (c/ch/p/t coda needs sắc or nặng) |
| `spelling_agreement` | `cí` → `kí`, `kà` → `cà`, `ghá` → `gá`, `ngê` → `nghê` |
| `telex_residue` | `Vieetj` → `Việt` |
| `spacing` | double spaces, `a ,b`, `cây .Trái`, `chưa ?` |
| `repeated_punct` | `,,` `!!` `..` (ellipsis `...` allowed) |
| `repeated_word` | `và và` |
| `sentence_capitalization` | lowercase after `.` `!` `?` |
| `common_misspellings` | 226 entries: `xử dụng` → `sử dụng`, `chia sẽ` → `chia sẻ`, `lãi xuất` → `lãi suất` |
| `proper_noun` | `việt nam` → `Việt Nam`, `tiếng nhật` → `tiếng Nhật` |
| `teencode` | `ko` → `không`, `dc` → `được` |
| `iy_consistency` | `kĩ` and `kỹ` mixed in one document |
| `number_format` | `1,234,567` → `1.234.567`, `5 %` → `5%` |
| `redundant_phrase` | `tái cấu trúc lại` → `tái cấu trúc`, `tối ưu nhất` → `tối ưu` |
| `sentence_length` | sentences over 70 syllables |

The misspelling table only lists sequences that are never correct; phrases that are wrong
only in some contexts (`cũng cố` in `cũng cố gắng`) are left out, so recall is limited by design.

### Vietnamese word list (optional)

Two more Vietnamese rules need a word list, which Fumint does not ship: the freely available
lists are GPL (Hồ Ngọc Đức's [Viet74K](https://github.com/duyet/vietnamese-wordlist), the
hunspell-vi dictionary) and cannot be embedded in an Apache-2.0 crate. Download one yourself and
point Fumint at it with `vi_dictionary = "Viet74K.txt"` in `.fumint.toml` or `--vi-dict=PATH`.
The format is one word or phrase per line; hunspell `.dic` files work too.

| rule | example |
| --- | --- |
| `unknown_syllable` | `triễn`, `kiễm`: well-formed syllables that no dictionary entry contains |
| `stray_syllable` | a syllable that only exists inside compounds, used outside all of them |

Context-dependent confusions between two real words (`sữa chữa`, `hổ trợ`) are **not** found by
the word list: swapping sound-alikes into word pairs was tried and produced almost only false
alarms on real text, so those stay in the hand-written `common_misspellings` table.

## Japanese

Morphological analysis by Lindera with an embedded IPADIC.

| group | rules |
| --- | --- |
| grammar | `ra_nuki` (食べれる), `i_nuki` (してる), `sa_ire` (読まさせる), `tari_tari`, `double_particle` (がが), `double_keigo` (おっしゃられる) |
| readability | `doubled_joshi` (東京で駅で), `no_chain` (AのBのCのD), `doubled_conjunction`, `double_negative`, `sentence_length`, `max_ten` |
| style | `desu_masu_mix`, `redundant` (することができる, 確認を行う, まず最初に), `kana_preferred` (する事, 下さい, 出来る), `okurigana` (行なう) |
| characters | `ascii_punct`, `fullwidth_alnum`, `halfwidth_kana`, `platform_dependent` (①㈱㎝), `bracket_pairs`, `latin_spacing`, `variant_spelling` (サーバー / サーバ) |

`--explain=vi` (or `explain = "vi"` in the configuration) adds a Vietnamese explanation to
every Japanese finding, for learners of Japanese.

## English

Spelling against an embedded word list of 158,000
forms, and rules for the mistakes that writers of English as a second language make most.

| group | rules |
| --- | --- |
| spelling | `spelling` (sistem → system), `dialect` (colour under `dialect = "american"`), `contraction` (dont, my cats name), `split_word` (my self, every thing, dis agreed) |
| capitals | `capitalization` (monday, i), `sentence_capitalization` |
| grammar | `a_an`, `article` (is good idea, for long time, the these, not same), `agreement` (he go, they was, the students is), `verb_form` (can went, didn't went, have went, am agree), `noun_number` (many reason, an advice, much people), `comparison` (more better) |
| word choice | `confusion` (its/it's, your/you're, then/than, there/their, were/where, could of, depend of), `repeated_word`, `informal` (gonna, thru) |
| punctuation, style | `introductory_comma` (For example we …), `comma` (before "but", after an opening clause), `spacing`, `sentence_length` |

Set the spelling with `dialect = "british"` or `--dialect`; turn the whole language off with
`disabled = ["en"]`. A capitalized word that is not in the list is taken for a name unless a
common word is one slip away, and `--fix` leaves a misspelling alone when there are several
candidates. The word list comes from the [English Speller Database](https://github.com/en-wl/wordlist)
(SCOWL; license in `src/en/LICENSE-wordlist`) and is rebuilt with `tools/en_lexicon.py`.
