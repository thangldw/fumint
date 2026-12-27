// Content script: watches the focused text field or rich-text editor, asks the background
// to check it, underlines the findings and offers fixes beside the word or in a panel on the
// badge. The text never leaves the browser.
(() => {
  const MAX_CHARS = 20000;
  const DEFAULTS = { enabled: true, disabledHosts: [] };
  const GROUPS = ["spelling", "grammar", "style"];
  let settings = DEFAULTS;
  let target = null; // adapter for the focused field
  let findings = [];
  let last = ""; // the text `findings` belongs to
  let shown = null; // null | "all" | the finding whose card is open
  let timer = 0;
  let seq = 0;
  const ignored = new Set(); // for this page view

  const msg = (key, ...args) => chrome.i18n.getMessage(key, args.map(String)) || key;

  // --- findings (the same decisions as web/www/js/text.js) ------------------------------------

  const SPELLING = new Set(["Spelling", "Typo", "Capitalization", "Eggcorn", "Malapropism", "Nonstandard"]);
  const STYLE = new Set(["Style", "Enhancement", "Readability", "Redundancy", "WordChoice", "Regionalism", "Formatting"]);
  const groupOf = (f) => (f.severity === "info" || STYLE.has(f.kind) ? "style" : SPELLING.has(f.kind) ? "spelling" : "grammar");
  const keyOf = (f) => `${f.rule}\u001f${f.text}`;
  // Advice needs a decision, and an English misspelling with several candidates is a guess.
  const certain = (f) =>
    f.suggestions.length > 0 && f.severity !== "info" && !(f.lang === "en" && f.kind === "Spelling" && f.suggestions.length > 1);
  const isWord = (f) => groupOf(f) === "spelling" && /^[\p{L}\p{N}\p{M}][\p{L}\p{N}\p{M} .'’+-]*$/u.test(f.text);
  const replacement = (f, s) => (s.kind === "remove" ? "" : s.kind === "insert_after" ? f.text + s.text : s.text);

  /** Certain findings from the end of the text to its start, without overlaps. */
  function fixable() {
    let limit = Infinity;
    return findings
      .filter(certain)
      .sort((a, b) => b.start16 - a.start16 || b.end16 - a.end16)
      .filter((f) => f.end16 <= limit && ((limit = f.start16), true));
  }

  /** Keeps findings in step with an edit until the next check; those it touches are dropped. */
  function shift(before, after) {
    const max = Math.min(before.length, after.length);
    let start = 0;
    while (start < max && before[start] === after[start]) start++;
    let tail = 0;
    while (tail < max - start && before[before.length - 1 - tail] === after[after.length - 1 - tail]) tail++;
    const end = before.length - tail;
    const delta = after.length - before.length;
    findings = findings.flatMap((f) =>
      f.end16 < start ? [f] : f.start16 >= end ? [{ ...f, start16: f.start16 + delta, end16: f.end16 + delta }] : [],
    );
  }

  // --- adapters -----------------------------------------------------------------------------

  const isField = (el) =>
    (el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && ["text", "search", ""].includes(el.type))) &&
    !el.readOnly &&
    !el.disabled;

  const MIRRORED = [
    "fontFamily", "fontSize", "fontWeight", "fontStyle", "fontStretch", "fontVariant", "fontFeatureSettings", "letterSpacing",
    "wordSpacing", "lineHeight", "textTransform", "textIndent", "textAlign", "direction", "tabSize", "wordBreak", "overflowWrap",
    "paddingTop", "paddingRight", "paddingBottom", "paddingLeft",
  ];

  // The text of a field cannot be styled, so a transparent copy of it is laid over the field
  // and only the underlines of that copy are visible.
  function fieldAdapter(el) {
    const single = el instanceof HTMLInputElement;
    return {
      el,
      text: () => el.value,
      caret: () => (el.selectionStart === el.selectionEnd ? el.selectionStart : -1),
      replace(start, end, text) {
        const want = el.value.slice(0, start) + text + el.value.slice(end);
        el.focus({ preventScroll: true });
        el.setSelectionRange(start, end);
        // Like typing: the page's framework sees it and the browser's undo covers it.
        document.execCommand(text ? "insertText" : "delete", false, text);
        if (el.value === want) return;
        el.setRangeText(text, start, end, "end");
        el.dispatchEvent(new Event("input", { bubbles: true }));
      },
      draw() {
        const text = el.value;
        const parts = [];
        let pos = 0;
        for (const f of findings) {
          if (f.start16 < pos) continue;
          const u = document.createElement("u");
          u.className = groupOf(f);
          u.dataset.at = f.start16;
          u.textContent = text.slice(f.start16, f.end16);
          parts.push(text.slice(pos, f.start16), u);
          pos = f.end16;
        }
        copy.replaceChildren(...parts, `${text.slice(pos)}\n`);
      },
      place() {
        mirror.hidden = !findings.length;
        if (!findings.length) return;
        const cs = getComputedStyle(el);
        const r = el.getBoundingClientRect();
        for (const p of MIRRORED) copy.style[p] = cs[p];
        copy.style.whiteSpace = single ? "pre" : cs.whiteSpace;
        if (single) copy.style.lineHeight = `${el.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom)}px`;
        copy.style.width = single ? "max-content" : `${el.clientWidth}px`;
        copy.style.minWidth = `${el.clientWidth}px`;
        copy.style.transform = `translate(${-el.scrollLeft}px,${-el.scrollTop}px)`;
        const left = r.left + el.clientLeft;
        const top = r.top + el.clientTop;
        Object.assign(mirror.style, {
          left: `${left + scrollX}px`, top: `${top + scrollY}px`, width: `${el.clientWidth}px`, height: `${el.clientHeight}px`,
          clipPath: clip(el, { left, top, right: left + el.clientWidth, bottom: top + el.clientHeight }),
        });
      },
      rect: (f) => copy.querySelector(`[data-at="${f.start16}"]`)?.getClientRects()[0],
      clear() {},
    };
  }

  /** Hides what a scrolled container of the field hides. */
  function clip(el, box) {
    const c = { ...box };
    for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
      if (getComputedStyle(p).overflow === "visible") continue;
      const r = p.getBoundingClientRect();
      c.left = Math.max(c.left, r.left);
      c.top = Math.max(c.top, r.top);
      c.right = Math.min(c.right, r.right);
      c.bottom = Math.min(c.bottom, r.bottom);
    }
    return `inset(${c.top - box.top}px ${box.right - c.right}px ${box.bottom - c.bottom}px ${c.left - box.left}px)`;
  }

  // A contenteditable host (Gmail, comment boxes, rich-text editors). Its text is the text
  // nodes in order, with a newline at <br> and before each block element, so offsets in that
  // text can be mapped back to (node, offset) pairs. Underlines use the CSS Custom Highlight
  // API: no change to the page's DOM.
  const canHighlight = typeof Highlight === "function" && !!CSS.highlights;

  function editableAdapter(el) {
    let map = []; // [{ node, start }]
    function read() {
      map = [];
      let text = "";
      const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        if (n.nodeType === Node.TEXT_NODE) {
          map.push({ node: n, start: text.length });
          text += n.data;
        } else if (n.tagName === "BR") {
          text += "\n";
        } else if (text && !text.endsWith("\n")) {
          const display = getComputedStyle(n).display;
          if (display !== "inline" && display !== "inline-block" && display !== "contents") text += "\n";
        }
      }
      return text;
    }
    function point(offset) {
      for (let i = map.length - 1; i >= 0; i--) {
        const { node, start } = map[i];
        if (offset >= start && offset <= start + node.data.length) return [node, offset - start];
      }
      return null;
    }
    function range(start, end) {
      const a = point(start);
      const b = point(end);
      if (!a || !b) return null;
      const r = document.createRange();
      r.setStart(...a);
      r.setEnd(...b);
      return r;
    }
    const clear = () => canHighlight && GROUPS.forEach((g) => CSS.highlights.delete(`fumint-${g}`));
    return {
      el,
      text: read,
      caret() {
        const sel = getSelection();
        const at = sel.isCollapsed && map.find((m) => m.node === sel.focusNode);
        return at ? at.start + sel.focusOffset : -1;
      },
      replace(start, end, text) {
        const r = range(start, end);
        if (!r) return;
        const sel = getSelection();
        sel.removeAllRanges();
        sel.addRange(r);
        // execCommand keeps the editor's own undo stack and change events working.
        document.execCommand(text ? "insertText" : "delete", false, text);
      },
      draw() {
        clear();
        if (!canHighlight || !findings.length) return;
        read(); // the editor may have replaced its nodes
        for (const g of GROUPS) {
          const ranges = findings.filter((f) => groupOf(f) === g).map((f) => range(f.start16, f.end16)).filter(Boolean);
          if (ranges.length) CSS.highlights.set(`fumint-${g}`, new Highlight(...ranges));
        }
      },
      place() {
        mirror.hidden = true;
      },
      rect: (f) => range(f.start16, f.end16)?.getClientRects()[0],
      clear,
    };
  }

  function adapterFor(el) {
    if (isField(el)) return fieldAdapter(el);
    if (!(el instanceof HTMLElement) || !el.isContentEditable) return null;
    let host = el;
    while (host.parentElement?.isContentEditable) host = host.parentElement;
    return editableAdapter(host);
  }

  // --- UI -----------------------------------------------------------------------------------

  const host = document.createElement("div");
  host.style.cssText = "position:absolute;z-index:2147483647;top:0;left:0;width:0;height:0";
  const root = host.attachShadow({ mode: "open" });
  root.innerHTML = `
    <style>
      :host { all: initial; color-scheme: light dark;
        --paper: light-dark(#fff,#1a1d28); --ink: light-dark(#1d2233,#e6e8f0); --mute: light-dark(#565c6e,#a9afc0);
        --edge: light-dark(#e0dbd1,#30364a); --tint: light-dark(#eaedfc,#262e52); --brand: light-dark(#3f57d1,#9aa8f2);
        --onbrand: light-dark(#fff,#10153a); --spelling: light-dark(#b23f3f,#f0908a); --grammar: var(--brand); --style: light-dark(#85590a,#e2b765); }
      [hidden] { display: none !important; }
      * { box-sizing: border-box; }
      .mirror { position: absolute; overflow: hidden; pointer-events: none; color-scheme: light; }
      .copy { color: transparent; margin: 0; }
      .copy u { text-decoration: underline 1.5px; text-underline-offset: 3px; text-decoration-skip-ink: none; }
      /* On the page's own background, so not from the panel's light or dark palette. */
      .copy .spelling { text-decoration-style: wavy; text-decoration-color: #cf4a4a; }
      .copy .grammar { text-decoration-color: #5a70e0; }
      .copy .style { text-decoration-style: dotted; text-decoration-color: #a87514; }
      button { font: inherit; color: inherit; cursor: pointer; }
      button:focus-visible { outline: 2px solid var(--brand); outline-offset: 2px; }
      .badge { position: absolute; min-width: 24px; height: 24px; padding: 0 7px; border: 0; border-radius: 12px;
               font: 600 12px/24px system-ui, sans-serif; color: #fff; background: #b23f3f; }
      .badge.ok { background: #3f57d1; }
      .panel { position: absolute; width: 330px; max-width: calc(100vw - 16px); display: flex; flex-direction: column; overflow: hidden;
               background: var(--paper); color: var(--ink); border: 1px solid var(--edge); border-radius: 10px;
               box-shadow: 0 12px 32px rgb(20 26 50 / .22); font: 14px/1.5 system-ui, sans-serif; text-align: left; }
      .head, .foot { flex: none; display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px 10px 8px 14px; }
      .head { border-bottom: 1px solid var(--edge); } .foot { border-top: 1px solid var(--edge); padding-left: 8px; }
      .items { overflow: auto; }
      .item { padding: 10px 14px 8px; }
      .item + .item { border-top: 1px solid var(--edge); }
      .q { font-weight: 600; overflow-wrap: anywhere; }
      .spelling .q { color: var(--spelling); } .grammar .q { color: var(--grammar); } .style .q { color: var(--style); }
      .q small { font-weight: 400; font-size: 13px; color: var(--mute); margin-left: 6px; }
      .m { white-space: pre-line; overflow-wrap: anywhere; }
      .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-top: 6px; }
      .fix, .all { min-height: 32px; padding: 3px 12px; border: 0; border-radius: 8px; background: var(--tint); font-weight: 600; text-align: left; overflow-wrap: anywhere; }
      .all, .fix:first-child { background: var(--brand); color: var(--onbrand); }
      .link { min-height: 30px; padding: 2px 6px; border: 0; background: none; color: var(--mute); font-size: 13px; }
      .link:hover { color: var(--ink); text-decoration: underline; }
    </style>
    <div class="mirror" hidden aria-hidden="true"><div class="copy"></div></div>
    <button class="badge" hidden type="button"></button>
    <div class="panel" hidden role="dialog" aria-label="Fumint"></div>`;
  const mirror = root.querySelector(".mirror");
  const copy = root.querySelector(".copy");
  const badge = root.querySelector(".badge");
  const panel = root.querySelector(".panel");

  const style = document.createElement("style");
  style.textContent =
    "::highlight(fumint-spelling){text-decoration:underline wavy #cf4a4a 1.5px;text-decoration-skip-ink:none}" +
    "::highlight(fumint-grammar){text-decoration:underline #5a70e0 2px;text-decoration-skip-ink:none}" +
    "::highlight(fumint-style){text-decoration:underline dotted #a87514 2px}";

  const resized = new ResizeObserver(() => place());

  function place() {
    if (!target) return;
    if (!target.el.isConnected) return detach();
    target.place();
    const r = target.el.getBoundingClientRect();
    badge.style.left = `${r.right + scrollX - 32}px`;
    badge.style.top = `${r.bottom + scrollY - 30}px`;
    if (panel.hidden) return;
    const word = typeof shown === "object" && shown && target.rect(shown);
    const box = word || r;
    const left = word ? box.left - 14 : Math.min(r.right, innerWidth - 8) - panel.offsetWidth;
    panel.style.left = `${Math.max(8, Math.min(left, innerWidth - panel.offsetWidth - 8)) + scrollX}px`;
    // Open on the side with more room, and never taller than that room.
    const below = innerHeight - box.bottom - 16;
    const above = box.top - 16;
    const up = below < 220 && above > below;
    panel.style.maxHeight = `${Math.min(400, Math.max(140, up ? above : below))}px`;
    panel.style.top = `${(up ? box.top - 6 : box.bottom + 6) + scrollY}px`;
    panel.style.transform = up ? "translateY(-100%)" : "none";
  }

  function make(tag, className, text, run) {
    const el = document.createElement(tag);
    if (className) el.className = className;
    if (text !== undefined) el.textContent = text;
    if (run) {
      el.type = "button";
      el.addEventListener("click", run);
    }
    return el;
  }

  // Spaces are drawn only where they are the point: at an end, or doubled.
  const visible = (s) => (/^\s|\s$|\s\s/.test(s) ? s.replace(/ /g, "␣") : s);

  function item(f) {
    const group = groupOf(f);
    const el = make("div", `item ${group}`);
    const q = make("div", "q", visible(f.text.length > 80 ? `${f.text.slice(0, 78)}…` : f.text));
    q.append(make("small", "", msg(`group${group[0].toUpperCase()}${group.slice(1)}`)));
    const acts = make("div", "acts");
    acts.append(
      ...f.suggestions.slice(0, 5).map((s) =>
        make("button", "fix", s.kind === "remove" ? msg("cardRemove") : visible(s.kind === "insert_after" ? f.text + s.text : s.text), () => fix(f, s)),
      ),
      make("button", "link", msg("cardIgnore"), () => {
        ignored.add(keyOf(f));
        findings = findings.filter((x) => !ignored.has(keyOf(x)));
        close(shown !== "all");
        render();
      }),
    );
    if (isWord(f)) acts.append(make("button", "link", msg("cardAddWord"), () => addWord(f)));
    el.append(q, make("div", "m", f.message), acts);
    return el;
  }

  function render() {
    badge.hidden = !target;
    // Advice (info) is listed but does not count as an error on the badge.
    const errors = findings.filter((f) => f.severity !== "info").length;
    badge.textContent = errors ? String(errors) : findings.length ? "·" : "✓";
    badge.setAttribute("aria-label", msg("badgeLabel", findings.length));
    badge.classList.toggle("ok", !errors);
    if (shown && shown !== "all") {
      shown = findings.find((f) => keyOf(f) === keyOf(shown) && f.start16 === shown.start16) ?? null;
    }
    panel.hidden = !shown;
    if (shown === "all") {
      const top = panel.querySelector(".items")?.scrollTop ?? 0;
      const head = make("div", "head");
      const sure = fixable().length;
      head.append(sure ? make("button", "all", msg("cardFixAll", sure), fixAll) : make("strong", "", "Fumint"), make("button", "link", msg("cardClose"), () => close()));
      const items = make("div", "items");
      items.append(...(findings.length ? findings.map(item) : [make("div", "item", msg("cardClean"))]));
      const foot = make("div", "foot");
      foot.append(make("button", "link", msg("cardSiteOff"), siteOff));
      panel.replaceChildren(head, items, foot);
      items.scrollTop = top;
    } else if (shown) {
      const items = make("div", "items");
      items.append(item(shown));
      panel.replaceChildren(items);
    }
    target?.draw();
    place();
  }

  function close(yes = true) {
    if (!yes) return;
    shown = null;
    panel.hidden = true;
  }

  // --- actions --------------------------------------------------------------------------------

  function apply(f, s) {
    if (target.text().slice(f.start16, f.end16) !== f.text) return false; // the page changed it
    target.replace(f.start16, f.end16, replacement(f, s));
    return true;
  }
  function fix(f, s) {
    close(shown !== "all");
    apply(f, s);
    check();
  }
  function fixAll() {
    const list = fixable();
    close();
    for (const f of list) if (!apply(f, f.suggestions[0])) break;
    check();
  }
  // Another tab may have changed the settings, so read them again before adding to them.
  function addWord(f) {
    close(shown !== "all");
    chrome.storage.sync.get({ words: [] }, ({ words }) => {
      chrome.storage.sync.set({ words: [...new Set([...words, f.text.trim()])] }, () => {
        if (chrome.runtime.lastError) ignored.add(keyOf(f)); // over the quota: at least stop flagging it here
        check();
      });
    });
  }
  function siteOff() {
    chrome.storage.sync.get(DEFAULTS, ({ disabledHosts }) =>
      chrome.storage.sync.set({ disabledHosts: [...new Set([...disabledHosts, location.hostname])] }),
    );
  }

  // --- checking -----------------------------------------------------------------------------

  const active = () => settings.enabled && !settings.disabledHosts.includes(location.hostname);

  function attach(el) {
    const a = adapterFor(el);
    if (!a || a.el === target?.el) return;
    detach();
    target = a;
    resized.observe(a.el);
    if (!host.isConnected) document.documentElement.append(host);
    if (canHighlight && !style.isConnected) document.documentElement.append(style);
    check();
  }

  function detach() {
    clearTimeout(timer);
    resized.disconnect();
    target?.clear();
    target = null;
    findings = [];
    seq++;
    mirror.hidden = true;
    close();
    render();
  }

  function check() {
    clearTimeout(timer);
    if (!target) return;
    const mine = ++seq;
    const current = target;
    const text = current.text();
    if (!text.trim() || text.length > MAX_CHARS) {
      findings = [];
      last = text;
      render();
      return;
    }
    try {
      chrome.runtime.sendMessage({ type: "fumint-lint", text }, (res) => {
        // Ignore stale answers and extension reloads.
        if (chrome.runtime.lastError || mine !== seq || target !== current) return;
        if (current.text() !== text) return schedule(); // changed by the page, without an input event
        findings = (res?.ok ? res.findings : []).filter((f) => !ignored.has(keyOf(f)));
        last = text;
        render();
      });
    } catch {
      detach(); // the extension was updated or removed; this copy of the script is orphaned
    }
  }

  function schedule() {
    clearTimeout(timer);
    timer = setTimeout(check, 300);
  }

  const within = (e) => target && (e.target === target.el || target.el.contains(e.target));

  document.addEventListener("focusin", (e) => {
    if (active() && e.target !== host) attach(e.target);
  });
  document.addEventListener("input", (e) => {
    if (!within(e)) return;
    const text = target.text();
    shift(last, text);
    last = text;
    if (shown !== "all") close();
    render();
    schedule();
  });
  // A click on an underlined word opens its card.
  document.addEventListener("click", (e) => {
    if (e.target === host) return;
    if (!within(e)) return close();
    const at = target.caret();
    const f = at < 0 ? null : findings.find((x) => x.start16 <= at && at <= x.end16);
    if (!f && !shown) return;
    shown = f ?? null;
    render();
  });
  document.addEventListener(
    "keydown",
    (e) => {
      if (e.key !== "Escape" || !shown) return;
      e.stopPropagation(); // close the card, not the page's own dialog
      close();
    },
    true,
  );
  badge.addEventListener("mousedown", (e) => e.preventDefault()); // keep focus in the field
  badge.addEventListener("click", () => {
    shown = shown === "all" ? null : "all";
    render();
  });
  panel.addEventListener("mousedown", (e) => e.preventDefault());
  addEventListener("scroll", (e) => e.target !== host && place(), true);
  addEventListener("resize", place);

  chrome.storage.sync.get(DEFAULTS, (s) => {
    settings = s;
    // The page may have focused a field before this script ran.
    if (active() && document.activeElement) attach(document.activeElement);
  });
  chrome.storage.onChanged.addListener((changes) => {
    for (const [k, v] of Object.entries(changes)) if (k in DEFAULTS) settings[k] = v.newValue ?? DEFAULTS[k];
    if (!active()) detach();
    else if (target) check(); // rules, words or style may have changed
    else if (document.activeElement) attach(document.activeElement);
  });
})();
