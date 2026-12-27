# Store listings

Text to paste into the store forms. The extension's name and short description come from
`extension/_locales/{en,ja,vi}/messages.json`, so each store shows them in the user's language.

Privacy policy URL (every store): <https://github.com/thangldw/fumint/blob/main/PRIVACY.md>
Support URL: <https://github.com/thangldw/fumint/issues>
Category: Productivity (Chrome, Edge); "Language Support" (Firefox); "Linters" (VS Code)

## Browser extension (Chrome Web Store, Edge Add-ons, Firefox Add-ons)

### Detailed description: English

Fumint checks what you write in any text field, in Vietnamese, Japanese and English, and
underlines the mistakes with a suggested fix.

- Vietnamese: tone marks and where they go, misspelled syllables, Telex leftovers, common
  misspellings, spacing and punctuation.
- Japanese: ら抜き and い抜き, doubled honorifics, です・ます mixed with plain style, doubled
  particles, okurigana and inconsistent spellings, with explanations in Vietnamese for learners.
- English: spelling with ranked suggestions, articles, agreement, verb forms, confusable words
  (its/it's, their/there) and commas.

Mixed text is fine: each paragraph, and each English phrase inside a Vietnamese or Japanese
sentence, is checked in its own language.

Click an underlined word to see why it is marked and fix it, ignore it, or add it to your
personal dictionary. The badge in the corner of the field lists everything and can fix all clear
errors at once. Rules, kind of text and English dialect are in the options, and Fumint can be
turned off for any site.

Everything runs inside your browser. Fumint does not send your text anywhere, needs no
account and collects nothing.

Fumint is open source (Apache-2.0): <https://github.com/thangldw/fumint>

### 詳細説明：日本語

Fumint は、Web ページのあらゆる入力欄で、日本語・ベトナム語・英語の文章をチェックし、誤りに
下線と修正候補を表示する拡張機能です。

- 日本語：ら抜き言葉・い抜き言葉、二重敬語、「です・ます」調と「だ・である」調の混在を検出します。
  助詞の重複、送り仮名の誤りや表記ゆれにも対応しています。ベトナム語での解説にも対応しており、日本語学習者の
  方にもご利用いただけます。
- ベトナム語：声調記号とその位置、綴りの誤り、Telex 入力の残りをチェックします。よくある誤記や
  スペース・句読点の誤りも検出します。
- 英語：修正候補付きのスペルチェックに加え、冠詞、主語と動詞の一致、動詞の形を確認します。
  混同しやすい語（its/it's、their/there など）やカンマの誤りも検出します。

複数の言語が混在する文章にも対応しています。段落ごと、また日本語やベトナム語の文中に含まれる
英語の語句ごとに、それぞれの言語として判定します。

下線の付いた語をクリックすると、理由と修正候補が表示されます。その場で修正するほか、無視したり、
個人辞書に追加したりできます。入力欄の隅のバッジからは、指摘の一覧と、確実な誤りの一括修正を
ご利用いただけます。ルール、文章の種類、英語のつづり（米・英など）は設定画面で変更でき、サイトごとに
オフにすることもできます。

処理はすべてブラウザ内で完結し、入力された文章を外部に送信することはありません。アカウント
登録は不要で、利用データの収集も一切行いません。

Fumint はオープンソースソフトウェア（Apache-2.0）です：<https://github.com/thangldw/fumint>

### Mô tả chi tiết: tiếng Việt

Fumint kiểm tra những gì bạn viết trong mọi ô nhập văn bản, bằng tiếng Việt, tiếng Nhật và
tiếng Anh, gạch chân lỗi và gợi ý cách sửa.

- Tiếng Việt: dấu thanh và vị trí đặt dấu, âm tiết viết sai, ký tự Telex còn sót, lỗi chính
  tả thường gặp, khoảng trắng và dấu câu.
- Tiếng Nhật: ら抜き, い抜き, kính ngữ kép, lẫn thể です・ます với thể thường, trợ từ lặp,
  okurigana và cách viết không thống nhất, kèm giải thích bằng tiếng Việt cho người học.
- Tiếng Anh: chính tả có gợi ý xếp hạng, mạo từ, hoà hợp chủ ngữ và động từ, dạng động từ,
  các từ dễ nhầm (its/it's, their/there) và dấu phẩy.

Văn bản trộn nhiều ngôn ngữ vẫn được kiểm tra đúng: mỗi đoạn, và mỗi cụm tiếng Anh nằm trong
câu tiếng Việt hay tiếng Nhật, được kiểm tra theo ngôn ngữ của nó.

Bấm vào chữ được gạch chân để xem lý do rồi sửa, bỏ qua hoặc thêm vào từ điển cá nhân. Nút ở góc
ô nhập liệt kê mọi lỗi và sửa một lần tất cả lỗi chắc chắn. Quy tắc, loại văn bản và kiểu chính
tả tiếng Anh nằm trong phần tuỳ chọn; bạn cũng có thể tắt Fumint trên từng trang web.

Mọi xử lý diễn ra trong trình duyệt của bạn. Fumint không gửi văn bản đi đâu, không cần tài
khoản và không thu thập dữ liệu.

Fumint là phần mềm mã nguồn mở (Apache-2.0): <https://github.com/thangldw/fumint>

### Privacy form (Chrome Web Store)

- Single purpose: "Checks spelling and grammar of Vietnamese, Japanese and English text that the
  user types into text fields, and suggests corrections."
- `storage`: "Saves the user's settings: which rules are on, the kind of text, the English
  dialect, the words in the user's personal dictionary and the sites where the extension is
  turned off."
- `activeTab`: "Lets the toolbar popup turn checking on or off for the site in the current tab."
- Content script on all sites: "The user can type text on any site; the script reads the text
  field the user is editing in order to check it, and draws the underlines. The text is checked
  inside the extension and never sent anywhere."
- Remote code: "No. All code, including the WebAssembly checker, is in the package."
- Data usage: no data collected; check all three certifications (not sold, not used for
  unrelated purposes, not used for creditworthiness).

### Firefox reviewer notes

The package contains WebAssembly compiled from Rust in this repository. Source archive:
`git archive --format=zip -o fumint-src.zip <tag>`. Build: install Rust with the
`wasm32-unknown-unknown` target and `wasm-bindgen-cli` at the version in `web/Cargo.lock`
(0.2.130), then run `./extension/build.sh`. The build downloads the IPADIC dictionary
(`ja-dict/prebuilt.json` names the archive and its SHA-256).

## VS Code Marketplace and Open VSX

Short description (from `editors/vscode/package.json`) is already set. Add to the listing:

> Needs the language server: install it with `cargo install fumint --features lsp`, or take
> `fumint` and `fumint-ls` from a GitHub release and keep them in one folder. Text is checked on
> your machine; nothing is sent anywhere.

## Images

All in `docs/images/`. The 128×128 icon comes from the package.

| File | Size | Where |
|---|---|---|
| `store-{en,ja,vi}.png` | 1280×800 | Screenshot 1, per language: the list of findings |
| `store-{en,ja,vi}-card.png` | 1280×800 | Screenshot 2, per language: the card beside a word |
| `store-promo-440x280.png` | 440×280 | Chrome: small promo tile (same for every language) |
| `store-marquee-1400x560.png` | 1400×560 | Chrome: marquee tile (same for every language) |
