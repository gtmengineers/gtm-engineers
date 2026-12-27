// The start page's problem screen (recover.rs): a title, what happened, and buttons that do something. The app puts the
// screen in window.__gtmProblem and calls gtmShow; the buttons call the app's desk_recover command.
(() => {
  const invoke = (action, extra) => {
    const t = window.__TAURI_INTERNALS__;
    if (!t) return Promise.reject(new Error("The app isn't ready yet. Try again in a moment."));
    return t.invoke("desk_recover", Object.assign({ action }, extra || {}));
  };
  const el = (tag, props, kids) => {
    const e = document.createElement(tag);
    Object.assign(e, props || {});
    for (const k of kids || []) e.append(k);
    return e;
  };
  window.gtmShow = (s) => {
    if (!s || !document.body) return;
    const say = el("div", { className: "say", role: "status" });
    const codeRow = el("div", { className: "buttons", hidden: true });
    const code = el("input", { placeholder: "Backup code", autocomplete: "off", spellcheck: false, ariaLabel: "Backup code" });
    const buttons = el("div", { className: "buttons" });
    const run = async (action, btn) => {
      if (action === "copy") {
        try { await navigator.clipboard.writeText(`${s.title}\n${s.text}\n\n${s.detail || ""}`); say.textContent = "Copied."; } catch (_) { say.textContent = "Couldn't copy."; }
        return;
      }
      for (const b of buttons.querySelectorAll("button")) b.disabled = true;
      say.textContent = "";
      try {
        const extra = action === "restore" && code.value.trim() ? { code: code.value.trim() } : {};
        const r = await invoke(action, extra);
        if (r && r.needsCode) {
          codeRow.hidden = false;
          say.textContent = "This backup was made with other keys. Enter its backup code, then click Restore a backup… again.";
          code.focus();
        } else if (r && r.file) {
          say.textContent = `Saved ${r.file}. Attach it to an email to hello@gtmengineers.si if you'd like help.`;
        } else if (r && r.canceled) {
          say.textContent = "";
        }
      } catch (e) {
        say.textContent = typeof e === "string" ? e : (e && e.message) || String(e);
      } finally {
        for (const b of buttons.querySelectorAll("button")) b.disabled = false;
      }
      void btn;
    };
    (s.actions || []).forEach((a, i) => {
      const b = el("button", { type: "button", textContent: a.label, className: i === 0 ? "primary" : "" });
      b.addEventListener("click", () => void run(a.action, b));
      buttons.append(b);
    });
    if (s.detail) {
      const b = el("button", { type: "button", textContent: "Copy details" });
      b.addEventListener("click", () => void run("copy", b));
      buttons.append(b);
    }
    codeRow.append(code);
    const kids = [el("h1", { textContent: s.title }), el("p", { textContent: s.text }), codeRow, buttons, say];
    if (s.detail) kids.push(el("details", {}, [el("summary", { textContent: "Details" }), el("pre", { textContent: s.detail })]));
    const card = el("div", { className: "card", role: "alert" }, kids);
    document.body.replaceChildren(el("div", { className: "problem" }, [card]));
    document.title = s.title;
  };
  const shown = () => { if (window.__gtmProblem) window.gtmShow(window.__gtmProblem); };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", shown); else shown();
})();
