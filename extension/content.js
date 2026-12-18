// Content script: watches the focused text field or rich-text editor, asks the background
// to check it, underlines findings where the browser allows and shows a badge with a fix
// panel. The text never leaves the browser.
(() => {
  const MAX_CHARS = 20000;
  const DEFAULTS = { enabled: true, disabledHosts: [] };
  let settings = DEFAULTS;
  let target = null; // adapter for the focused field
  let findings = [];
  let timer = 0;
  let seq = 0;

  // --- adapters -----------------------------------------------------------------------------

  const isField = (el) =>
    el instanceof HTMLTextAreaElement ||
    (el instanceof HTMLInputElement && ["text", "search", ""].includes(el.type));

  function fieldAdapter(el) {
    return {
      el,
      text: () => el.value,
      replace(start, end, text) {
        el.setRangeText(text, start, end, "end");
        // Let the page's own framework see the change.
        el.dispatchEvent(new Event("input", { bubbles: true }));
      },
      ranges: () => [],
    };
  }

  // A contenteditable host (Gmail, comment boxes, rich-text editors). Its text is the text
  // nodes in order, with a newline at <br> and before each block element, so offsets in that
  // text can be mapped back to (node, offset) pairs.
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
    return {
      el,
      text: read,
      replace(start, end, text) {
        const r = range(start, end);
        if (!r) return;
        const sel = getSelection();
        sel.removeAllRanges();
        sel.addRange(r);
        // execCommand keeps the editor's own undo stack and change events working.
        document.execCommand(text ? "insertText" : "delete", false, text);
      },
      ranges: (list) => list.map((f) => range(f.start16, f.end16)).filter(Boolean),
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
      :host { all: initial; }
      .badge { position:absolute; min-width:22px; height:22px; padding:0 6px; border:0; border-radius:11px;
               font:600 12px/22px system-ui,sans-serif; color:#fff; background:#b04a4a; cursor:pointer; }
      .badge.ok { background:#4d735b; }
      .panel { position:absolute; width:320px; max-height:320px; overflow:auto; background:#fff; color:#1f2a23;
               border:1px solid #e4e0d8; border-radius:14px; box-shadow:0 8px 28px rgb(31 42 35/.12);
               font:13px/1.45 system-ui,sans-serif; }
      .item { padding:8px 12px; border-bottom:1px solid #efece6; }
      .item.info .q { color:#8f6512; }
      .q { font-weight:600; color:#b04a4a; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
      .m { margin:2px 0 6px; white-space:pre-line; }
      .fix { font:inherit; margin:0 6px 4px 0; padding:3px 8px; border:1px solid #e4e0d8; border-radius:999px;
             background:#fff; color:inherit; cursor:pointer; }
      .fix:hover { border-color:#4d735b; }
    </style>
    <button class="badge" hidden type="button" aria-label="Fumint"></button>
    <div class="panel" hidden></div>`;
  const badge = root.querySelector(".badge");
  const panel = root.querySelector(".panel");

  // Underlines use the CSS Custom Highlight API: no change to the page's DOM.
  const canHighlight = typeof Highlight === "function" && !!CSS.highlights;
  const style = document.createElement("style");
  style.textContent =
    "::highlight(fumint){text-decoration:underline wavy #b04a4a;text-decoration-skip-ink:none}" +
    "::highlight(fumint-info){text-decoration:underline dotted #8f6512}";

  function underline() {
    if (!canHighlight) return;
    CSS.highlights.delete("fumint");
    CSS.highlights.delete("fumint-info");
    if (!target) return;
    const warn = target.ranges(findings.filter((f) => f.severity !== "info"));
    const info = target.ranges(findings.filter((f) => f.severity === "info"));
    if (warn.length) CSS.highlights.set("fumint", new Highlight(...warn));
    if (info.length) CSS.highlights.set("fumint-info", new Highlight(...info));
  }

  function place() {
    if (!target) return;
    const r = target.el.getBoundingClientRect();
    badge.style.left = `${r.right + scrollX - 30}px`;
    badge.style.top = `${r.bottom + scrollY - 28}px`;
    panel.style.left = `${Math.max(8, Math.min(r.right, innerWidth - 8) + scrollX - 320)}px`;
    // Open on the side of the field with more room, and never taller than that room.
    const below = innerHeight - r.bottom - 12;
    const above = r.top - 12;
    const up = below < 200 && above > below;
    const room = Math.max(120, up ? above : below);
    panel.style.maxHeight = `${Math.min(320, room)}px`;
    panel.style.top = `${(up ? r.top - 4 : r.bottom + 4) + scrollY}px`;
    panel.style.transform = up ? "translateY(-100%)" : "none";
  }

  function render() {
    badge.hidden = !target;
    // Advice (info) is listed but does not count as an error on the badge.
    const errors = findings.filter((f) => f.severity !== "info").length;
    badge.textContent = errors ? String(errors) : findings.length ? "·" : "✓";
    badge.classList.toggle("ok", !errors);
    panel.replaceChildren(
      ...findings.map((f, i) => {
        const item = document.createElement("div");
        item.className = `item ${f.severity}`;
        const q = document.createElement("div");
        q.className = "q";
        q.textContent = `“${f.text}”`;
        q.title = f.text;
        const m = document.createElement("div");
        m.className = "m";
        m.textContent = f.message;
        item.append(q, m);
        f.suggestions.forEach((s, j) => {
          const b = document.createElement("button");
          b.type = "button";
          b.className = "fix";
          b.dataset.i = i;
          b.dataset.j = j;
          b.textContent = s.kind === "remove" ? chrome.i18n.getMessage("cardRemove") || "Remove" : `→ ${s.text.replace(/ /g, "␣")}`;
          item.append(b);
        });
        return item;
      }),
    );
    if (!findings.length) panel.hidden = true;
    underline();
    place();
  }

  // --- checking -----------------------------------------------------------------------------

  const active = () => settings.enabled && !settings.disabledHosts.includes(location.hostname);

  function detach() {
    target = null;
    findings = [];
    seq++;
    panel.hidden = true;
    render();
  }

  function check() {
    if (!target) return;
    const mine = ++seq;
    const current = target;
    const text = current.text();
    if (!text.trim() || text.length > MAX_CHARS) {
      findings = [];
      render();
      return;
    }
    chrome.runtime.sendMessage({ type: "fumint-lint", text }, (res) => {
      // Ignore stale answers and extension reloads.
      if (chrome.runtime.lastError || mine !== seq || target !== current) return;
      findings = res?.ok ? res.findings : [];
      render();
    });
  }

  function schedule() {
    clearTimeout(timer);
    timer = setTimeout(check, 300);
  }

  document.addEventListener("focusin", (e) => {
    if (!active()) return;
    const a = adapterFor(e.target);
    if (!a || a.el === target?.el) return;
    target = a;
    if (!host.isConnected) document.documentElement.append(host);
    if (canHighlight && !style.isConnected) document.documentElement.append(style);
    findings = [];
    check();
  });
  document.addEventListener("input", (e) => {
    if (target && (e.target === target.el || target.el.contains(e.target))) schedule();
  });
  badge.addEventListener("mousedown", (e) => e.preventDefault()); // keep focus in the field
  badge.addEventListener("click", () => {
    if (findings.length) panel.hidden = !panel.hidden;
    place();
  });
  panel.addEventListener("mousedown", (e) => e.preventDefault());
  panel.addEventListener("click", (e) => {
    const b = e.target.closest(".fix");
    if (!b || !target) return;
    const f = findings[+b.dataset.i];
    const s = f.suggestions[+b.dataset.j];
    const original = target.text().slice(f.start16, f.end16);
    const text = s.kind === "remove" ? "" : s.kind === "insert_after" ? original + s.text : s.text;
    target.replace(f.start16, f.end16, text);
    schedule();
  });
  addEventListener("scroll", place, true);
  addEventListener("resize", place);

  chrome.storage.sync.get(DEFAULTS, (s) => {
    settings = s;
  });
  chrome.storage.onChanged.addListener((changes) => {
    for (const [k, v] of Object.entries(changes)) if (k in DEFAULTS) settings[k] = v.newValue;
    if (!active()) detach();
    else if (target) check(); // rules or style may have changed
  });
})();
