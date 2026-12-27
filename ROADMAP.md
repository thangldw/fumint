# Roadmap

What is planned, and what is known not to work. What exists is in the [README](README.md) and the
[changelog](CHANGELOG.md).

## Next

- Browser extension in the Chrome Web Store, Edge Add-ons and Firefox Add-ons; it has not been run in Firefox yet.
- Run the Obsidian plugin inside Obsidian (so far tested with its API stubbed), and the Homebrew formula with `brew`.
- Rewriting with the local model in the browser extension and the language server.

## Rules

- Vietnamese: capitalization of organization names, date formats.
- Japanese: 常用漢字 check, more 表記ゆれ pairs.
- English: articles before a bare noun, prepositions, tense. Patterns add one case at a time; the rest needs a
  language model.
- Business e-mail structure (openings, closings); the `business` preset covers wording only.

## Ideas, not started

- Vietnamese–Japanese translation check: omissions, numbers, terminology.
- Word, Outlook, Slack, Teams and mobile keyboards.
- Batch check of Word, Excel, PowerPoint and PDF files.
- Shared style guides and rule packs for teams; an HTTP API.

## Known limits

- Google Docs draws its text on a canvas, which an extension cannot read; it would need a Docs add-on.
- Confusions between two real Vietnamese words (`quyển xách`) are left to the local model: a word-list approach
  gave 89 findings with one real error on UD Vietnamese-VTB.
- Unknown capitalized English words are taken for names and not reported.
