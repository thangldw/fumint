# Publishing

Each channel below is independent. Do them in this order the first time: the later ones link
to the earlier ones.

Before anything else:

1. **Make the repository public** (Settings → General → Danger Zone → Change visibility). The
   GitHub Action, the pre-commit hook, Homebrew, the Obsidian download button and every
   "repository" link on the stores need it.
2. Run the checks: `cargo fmt --check && cargo clippy --features lsp --all-targets -- -D warnings && cargo test --features lsp`.
3. Versions live in five files; bump the ones you publish: `Cargo.toml`, `web/npm/package.json`,
   `editors/vscode/package.json`, `extension/manifest.json`, `editors/obsidian/manifest.json`.
   Move the "unreleased" heading of `CHANGELOG.md` to the version and date.
4. Optional rehearsal: Actions → Release → **Run workflow** on `main` builds everything and keeps
   the files as workflow artifacts, without a release.

Store texts (English, Japanese, Vietnamese), permission justifications and reviewer notes are in
[store-listing.md](store-listing.md); screenshots are `docs/images/store-*.png` (1280×800); the
privacy policy is [PRIVACY.md](../PRIVACY.md).

## 1. GitHub release (binaries, extension zip, Obsidian files)

There is no release workflow (removed on 2026-12-18), so releases are built locally. For each
target you can build on your machine (`aarch64-apple-darwin`, `x86_64-apple-darwin`; Linux musl and
Windows need a machine or cross toolchain for that target):

```sh
cargo build --release --locked --features lsp --target aarch64-apple-darwin
./extension/build.sh
./editors/obsidian/build.sh
```

Pack `fumint` and `fumint-ls` with `THIRD-PARTY-NOTICES.txt` into `fumint-<tag>-<target>.tar.gz`
(`.zip` for Windows) with a `.sha256` file, then tag and attach everything:

```sh
git tag v0.1.0 && git push origin v0.1.0
gh release create v0.1.0 fumint-*.tar.gz fumint-*.sha256 fumint-extension.zip
```

Mark a tag with a hyphen (`v0.1.0-rc.1`) as a prerelease (`--prerelease`). The GitHub Action
(`uses: thangldw/fumint@<tag>`) downloads `fumint-<tag>-x86_64-unknown-linux-gnu.tar.gz`, so a release without it makes the
action build from source.

## 2. crates.io

1. Sign in at <https://crates.io> with GitHub and verify your e-mail address
   (Account Settings → Profile).
2. Account Settings → API Tokens → New Token with the `publish-new` and `publish-update` scopes.
3. Publish:

   ```sh
   cargo login            # paste the token
   cargo publish --dry-run
   cargo publish
   ```

Notes: a published version can be yanked, but never deleted or replaced. The `docs.rs` build runs
without network access, so `Cargo.toml` tells it to skip the `ja` feature (the dictionary is
downloaded at build time). The name `fumint` was free on 2026-12-04.

## 3. npm

1. Create an account at <https://www.npmjs.com> and turn on two-factor authentication.
2. Build and publish:

   ```sh
   ./web/build-npm.sh       # needs: rustup target add wasm32-unknown-unknown, wasm-bindgen-cli 0.2.130
   cd web/npm
   npm login
   npm publish --dry-run    # lists the files
   npm publish
   ```

The package carries both builds (about 22 MB unpacked, 9 MB packed, most of it the Japanese dictionary).
The name `fumint` was free on 2026-12-04. A version cannot be published again after it is
unpublished.

## 4. VS Code Marketplace (and Open VSX)

1. Sign in at <https://marketplace.visualstudio.com/manage> with a Microsoft account and
   **Create publisher** with ID `thangldw` (it must equal `publisher` in
   `editors/vscode/package.json`; the ID is permanent).
2. Package:

   ```sh
   cd editors/vscode
   npm install
   npx @vscode/vsce package      # writes fumint-vscode-0.2.0.vsix
   ```

3. Upload: on the publisher page choose **New extension → Visual Studio Code** and drop the
   `.vsix` file. This needs no token.

Azure DevOps personal access tokens, which `vsce publish` used to need, were retired on
2026-12-01. To publish from GitHub Actions instead, add a Trusted Publishing policy on the
publisher page (repository, workflow file) and run `npx @vscode/vsce publish --oidc` in a job
with `permissions: id-token: write`.

Open VSX (VSCodium, Cursor and others): create an account at <https://open-vsx.org>, sign the
publisher agreement, create a token, then
`npx ovsx create-namespace thangldw -p TOKEN && npx ovsx publish fumint-vscode-0.2.0.vsix -p TOKEN`.

The extension only starts `fumint-ls`, a launcher for `fumint --lsp`; users install both binaries themselves
(`cargo install fumint --features lsp` or a release archive). Say so in the listing.

## 5. Chrome Web Store

1. Register at <https://chrome.google.com/webstore/devconsole> (one-time US$5 fee) and verify
   the contact e-mail address.
2. `./extension/build.sh` writes `extension/fumint-extension.zip` (or take it from the release).
3. **New item** → upload the zip, then fill in:
   - Store listing: the detailed description and category from
     [store-listing.md](store-listing.md), in each language you add; the screenshots
     `docs/images/store-ja.png`, `store-vi.png`, `store-en.png` (1280×800); the name, summary and
     128×128 icon are taken from the package (`_locales`).
   - Privacy: the single purpose, the justifications for `storage`, `activeTab` and the content
     script, and the data-usage answers in [store-listing.md](store-listing.md); privacy-policy
     URL `https://github.com/thangldw/fumint/blob/main/PRIVACY.md`.
4. **Submit for review**. Extensions that run on all sites get a longer review, usually days.

The same zip can be submitted to Microsoft Edge Add-ons through
<https://partner.microsoft.com/dashboard/microsoftedge> (free).

## 6. Firefox Add-ons (AMO)

1. Sign in at <https://addons.mozilla.org/developers/>.
2. Check the package: `npx web-ext lint -s extension --ignore-files build.sh README.md fumint-extension.zip`
   (the `service_worker` warning is expected: Firefox uses `background.scripts`).
3. **Submit a New Add-on** → "On this site" → upload `fumint-extension.zip`.
4. The package contains compiled WebAssembly, so AMO asks for the source: upload a source
   archive of the repository (`git archive --format=zip -o fumint-src.zip HEAD`) and give the
   build steps: `rustup target add wasm32-unknown-unknown`,
   `cargo install wasm-bindgen-cli --version 0.2.130`, `./extension/build.sh`.
5. The manifest already declares `data_collection_permissions: none`, which AMO requires of
   new extensions, and a minimum of Firefox 140.

The extension has not been run in Firefox yet. Load it once through `about:debugging` → "This
Firefox" → "Load Temporary Add-on" before submitting.

## 7. Homebrew

After the first release, add the archive to `Formula/fumint.rb` so that `brew install fumint`
works without `--HEAD`:

```ruby
url "https://github.com/thangldw/fumint/archive/refs/tags/v0.1.0.tar.gz"
sha256 "<output of: curl -L <url> | shasum -a 256>"
```

Users: `brew tap thangldw/fumint https://github.com/thangldw/fumint && brew install fumint`.

## 8. Obsidian

By hand or through BRAT, the release files are enough (see `editors/obsidian/README.md`).
The community plugin list needs more: a repository with `manifest.json` at its root and
releases whose tag equals the plugin version without a `v`. That does not fit this monorepo,
so create a small repository (for example `obsidian-fumint`) that holds `manifest.json`,
`versions.json` and a README, attach `main.js`, `manifest.json` and `styles.css` to its
releases, then open a pull request adding it to `community-plugins.json` in
<https://github.com/obsidianmd/obsidian-releases>. Run the plugin in Obsidian first: it has
only been tested against CodeMirror with the Obsidian API stubbed.
