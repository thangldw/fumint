// Content script: watches the focused text field, asks the service worker to check it and
// shows a badge with the number of findings. The text never leaves the browser.
(() => {
  const MAX_CHARS = 20000;
  let field = null;
  let findings = [];
  let timer = 0;
  let seq = 0;

  const host = document.createElement("div");
  host.style.cssText = "position:absolute;z-index:2147483647;top:0;left:0;width:0;height:0";
  const root = host.attachShadow({ mode: "open" });
  root.innerHTML = `
    <style>
      :host { all: initial; }
      .badge { position:absolute; min-width:22px; height:22px; padding:0 6px; border:0; border-radius:11px;
               font:600 12px/22px system-ui,sans-serif; color:#fff; background:#c8361b; cursor:pointer; }
      .badge.ok { background:#4d6b3c; }
      .panel { position:absolute; width:320px; max-height:320px; overflow:auto; background:#fffdf7; color:#16140f;
               border:1px solid #d9d2c0; border-radius:8px; box-shadow:0 6px 24px #0003;
               font:13px/1.45 system-ui,sans-serif; }
      .item { padding:8px 12px; border-bottom:1px solid #eee6d4; }
      .q { font-weight:700; color:#c8361b; overflow-wrap:anywhere; }
      .m { margin:2px 0 6px; white-space:pre-line; }
      .fix { font:inherit; margin:0 6px 4px 0; padding:3px 8px; border:1px solid #d9d2c0; border-radius:5px;
             background:#fff; color:inherit; cursor:pointer; }
      .fix:hover { border-color:#16140f; }
    </style>
    <button class="badge" hidden type="button" aria-label="Fumint"></button>
    <div class="panel" hidden></div>`;
  const badge = root.querySelector(".badge");
  const panel = root.querySelector(".panel");

  const isField = (el) =>
    el instanceof HTMLTextAreaElement ||
    (el instanceof HTMLInputElement && ["text", "search", ""].includes(el.type));

  function place() {
    if (!field) return;
    const r = field.getBoundingClientRect();
    badge.style.left = `${r.right + scrollX - 30}px`;
    badge.style.top = `${r.bottom + scrollY - 28}px`;
    panel.style.left = `${Math.max(8, r.right + scrollX - 320)}px`;
    panel.style.top = `${r.bottom + scrollY + 4}px`;
  }

  function render() {
    badge.hidden = !field;
    badge.textContent = findings.length ? String(findings.length) : "✓";
    badge.classList.toggle("ok", !findings.length);
    panel.replaceChildren(
      ...findings.map((f, i) => {
        const item = document.createElement("div");
        item.className = "item";
        const q = document.createElement("div");
        q.className = "q";
        q.textContent = `“${f.text}”`;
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
          b.textContent = s.kind === "remove" ? "Xoá" : `→ ${s.text.replace(/ /g, "␣")}`;
          item.append(b);
        });
        return item;
      }),
    );
    if (!findings.length) panel.hidden = true;
    place();
  }

  function check() {
    if (!field) return;
    const target = field;
    const text = target.value;
    const mine = ++seq;
    if (!text.trim() || text.length > MAX_CHARS) {
      findings = [];
      render();
      return;
    }
    chrome.runtime.sendMessage({ type: "fumint-lint", text }, (res) => {
      // Ignore stale answers and extension reloads.
      if (chrome.runtime.lastError || mine !== seq || field !== target) return;
      findings = res?.ok ? res.findings : [];
      render();
    });
  }

  function apply(f, s) {
    const t = field.value;
    const original = t.slice(f.start16, f.end16);
    const text = s.kind === "remove" ? "" : s.kind === "insert_after" ? original + s.text : s.text;
    field.setRangeText(text, f.start16, f.end16, "end");
    // Let the page's own framework see the change.
    field.dispatchEvent(new Event("input", { bubbles: true }));
  }

  document.addEventListener("focusin", (e) => {
    if (!isField(e.target)) return;
    field = e.target;
    if (!host.isConnected) document.documentElement.append(host);
    check();
  });
  document.addEventListener("input", (e) => {
    if (e.target !== field) return;
    clearTimeout(timer);
    timer = setTimeout(check, 300);
  });
  badge.addEventListener("mousedown", (e) => e.preventDefault()); // keep focus in the field
  badge.addEventListener("click", () => {
    if (findings.length) panel.hidden = !panel.hidden;
    place();
  });
  panel.addEventListener("mousedown", (e) => e.preventDefault());
  panel.addEventListener("click", (e) => {
    const b = e.target.closest(".fix");
    if (!b) return;
    const f = findings[+b.dataset.i];
    apply(f, f.suggestions[+b.dataset.j]);
  });
  addEventListener("scroll", place, true);
  addEventListener("resize", place);
})();
