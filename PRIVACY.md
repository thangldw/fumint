# Privacy policy

Fumint checks text on the device it runs on. This policy covers the command-line tool, the
language server, the web app, the browser extension, the VS Code extension, the Obsidian plugin and the npm
package.

## What is collected

Nothing. Fumint has no account, no analytics, no telemetry and no advertising, and it does not
send the text you check, or anything about you, to the authors or to anyone else.

## Network access

- **Browser extension**: makes no network requests. It reads the text field you are typing in
  to check it, inside the browser. Your settings (which rules are on, which sites are excluded)
  and the words in your personal dictionary
  are kept with `chrome.storage.sync`, so the browser may synchronize them between your own
  devices through your browser account.
- **Web app** (`web/www`): downloads its own files, including the Japanese dictionary, from the
  server that hosts it. Documents and settings stay in the browser's local storage. The optional
  Rewrite panel sends the passage you choose to a language model server on the same machine
  (`localhost` or `127.0.0.1`); the page's security policy blocks every other address.
- **Obsidian plugin**: Japanese and English checking needs one file, `fumint-ja.gz.wasm`. When
  you press the download button, the plugin fetches it once from the project's GitHub releases.
  GitHub sees that request as it sees any download. Nothing else is sent.
- **Command line, language server, VS Code extension, npm package**: make no network requests,
  except the optional `--ai` and `--rewrite` features, which send the text to a language model
  server you run yourself. By default only an address on the same machine is accepted
  (`localhost`, `127.0.0.1`, `::1`); another address is used only if you set `remote = true`
  under `[ai]` in `.fumint.toml`, and then the text goes to the server you named.
- **Building from source** downloads the Japanese dictionary once, at build time.

## Changes

Changes to this policy are made in this file, and its history is the record of them.

Contact: <https://github.com/thangldw/fumint/issues>
