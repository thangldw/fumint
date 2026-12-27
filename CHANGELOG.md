# Changelog

## Unreleased

- Web app: the demo page is now a full editor. Several documents with search, backup and import; opens `.txt`, `.md` and `.docx`; a card beside each underlined word (fix, ignore, add to dictionary, turn off the rule); spelling, grammar and style groups; settings that are remembered; interface in Vietnamese, English and Japanese; phone layout; command list (Ctrl/⌘+K); offline use and installation. Checking runs in a worker, so long texts no longer block typing, and Ctrl/⌘+Z undoes fixes. The old draft and theme are carried over.
- Web app: “Rewrite” panel for a language model on the same machine: contextual proofreading, polite, formal, plain, concise, and restoring Vietnamese diacritics.
- Web app: fonts are served with the page instead of from Google Fonts, and a Content-Security-Policy limits connections to the page's own files and this machine.
- “Fix all” in the web app no longer applies advice (`info` findings); those are left to the writer.
- Browser extension 0.6.0: underlines in `<textarea>` and `<input>` too, a card on click, fix all, ignore, personal dictionary, English dialect, “turn off on this site” from the panel, dark panel, rule search in the options.
- New icon in the brand blue (web app, browser extension, VS Code).
- Browser extension 0.5.2: the new look (below) in the popup, options page and in-page panel.
- Look: the web demo, the extension popup and options pages, and the extension’s in-page badge and panel move to the palette shared with thangldw.github.io (tokens from its DESIGN.md: warm cream `#FAF8F5` ground, white cards with large radii, blue `#3F57D1` brand and banner, rose for findings, mint for clean; matching dark mode). Text keeps WCAG AA contrast. No change to features or wording.
- `[[rule]]` in `.fumint.toml`: project regex rules with a message and an optional replacement (`$1` capture groups), reported as the `custom` rule.
- Dependencies: Lindera 7.4 (IPADIC prebuilt 7.4.1), ureq 3, toml 1, serde_json 1.0.157. VS Code extension: vscode-languageclient 12, which needs VS Code 1.91 or later.
- Web demo: a lifetime “🌸 đã sửa N lỗi” counter under the notes (every applied suggestion counts; `fumint-fixed` in `localStorage`).
- Web demo: focus mode (✎ Tập trung, Ctrl+.) shows only the sheet and toolbar; Esc leaves.
- Web demo: word/character counts and an estimated reading time (Japanese counted by character).
- Web demo: keyboard shortcuts (Alt+↓/↑ between findings, Alt+Enter applies the first suggestion, Ctrl+Shift+F fixes all) and a light/dark/system theme switch.
- Web demo: draft autosave, cleanliness bar, findings tally by kind, English sample, copy button, and a 合格 seal when the text is clean. The page now declares UTF-8 and a viewport, so it renders correctly from servers that send no charset.

## 0.1.1 (2026-12-06)

- CLI: `-V` / `--version`.
- Browser extension 0.5.1: the `sentence_length` advice starts switched off (turn it on in Options).
- Known limitation, documented: Vietnamese written without diacritics ("hom nay troi dep") is not detected.

## 0.1.0 (2026-12-05)

First public release.

- **Vietnamese**: tone marks and their placement (old and new style), invalid syllables, Telex
  residue, common misspellings, proper nouns, teencode, i/y consistency, number format,
  redundant phrases, spacing and punctuation; optional word lists (Viet74K, Hunspell).
- **Japanese**: ら抜き, い抜き, さ入れ, 二重敬語, です・ます mixed with plain style, doubled
  particles, の chains, kana preference, okurigana, variant spellings, brackets, punctuation and
  width, platform-dependent characters; explanations in Vietnamese for learners (`--explain=vi`).
  Morphological analysis with Lindera and IPADIC, built into the binary.
- **English**: its own word list (SCOWL) and 19 rules: spelling with ranked suggestions, dialects,
  articles, agreement, verb forms, noun number, confusable words, commas and more. On the JFLEG
  test set it finds as many corrections as Harper 3.2 with higher precision (0.987 against
  0.959); see README, Status.
- Mixed documents: the language is detected per paragraph, and English phrases inside Vietnamese
  or Japanese lines are checked as English.
- Markdown, HTML, LaTeX and comments in source code; `--fix`, `--stats`, JSON and GitHub
  annotations; `.fumint.toml` project settings, presets and term lists.
- Optional pass by a language model running on the same machine (`--ai`, `--rewrite`).
- Language server (`fumint --lsp`, `fumint-ls`), VS Code extension, Obsidian plugin, browser
  extension (Chrome, Edge, Firefox), npm package, GitHub Action, pre-commit hook, Homebrew.
