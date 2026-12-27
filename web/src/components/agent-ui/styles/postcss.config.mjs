// PostCSS for the agent screens' CSS only (agent.css and what it imports). The project has no root PostCSS config, so
// Turbopack uses this one for CSS files in this folder and Next's default everywhere else.
//
// After Tailwind builds the CSS, `agentScope`:
// 1. keeps the reset (layer agent-base) inside .agent-root and off old screens shown in the panel (.legacy),
// 2. unwraps every @layer, so these rules compete with the app's unlayered CSS on specificity and order,
// 3. maps BoardUI's `.dark` to the app's own dark theme (html[data-theme="dark"], and "system" when the OS is dark),
// 4. puts the theme's variables on .agent-root instead of :root.

const NOT_LEGACY = ":not(:where(.legacy, .legacy *))";
const IN_ROOT = ":where(.agent-root)";

/** `::after` → `:not(...)::after`; `h1` → `h1:not(...)`; `abbr:where([title])` → `abbr:where([title]):not(...)`. */
function scopeSelector(sel) {
  const s = sel.trim();
  if (/^(html|:host|:root)\b/.test(s)) return s;
  const pseudo = s.search(/::/);
  // Inside the agent root only (the app's own dialogs render on <body> and keep their styles), never inside .legacy.
  if (pseudo === 0) return `${IN_ROOT} ${NOT_LEGACY}${s}`;
  if (pseudo > 0) return `${IN_ROOT} ${s.slice(0, pseudo)}${NOT_LEGACY}${s.slice(pseudo)}`;
  return `${IN_ROOT} ${s}${NOT_LEGACY}`;
}

const splitSelectors = (sel) => {
  const out = []; let depth = 0, cur = "", esc = false;
  for (const ch of sel) {
    if (esc) { cur += ch; esc = false; continue; }
    if (ch === "\\") { cur += ch; esc = true; continue; }
    if (ch === "(" || ch === "[") depth++;
    if (ch === ")" || ch === "]") depth--;
    if (ch === "," && depth === 0) { out.push(cur); cur = ""; } else cur += ch;
  }
  out.push(cur);
  return out.map((x) => x.trim()).filter(Boolean);
};

const DARK = ':root[data-theme="dark"]';
const SYSTEM = ':root[data-theme="system"]';

const agentScope = () => ({
  postcssPlugin: "agent-scope",
  OnceExit(root, { AtRule }) {
    // 1. Reset rules skip old screens.
    root.walkAtRules("layer", (at) => {
      if (at.params.trim() !== "agent-base") return;
      at.walkRules((rule) => {
        if (rule.parent?.type === "atrule" && /keyframes/.test(rule.parent.name)) return;
        rule.selector = splitSelectors(rule.selector).map(scopeSelector).join(",\n");
      });
    });
    // 2. Unwrap layers (in place, so the order stays theme → base → utilities).
    root.walkAtRules("layer", (at) => {
      if (!at.nodes) at.remove();
      else at.replaceWith(at.nodes);
    });
    // 3. `.dark` → the app's dark theme; a copy for "system" under prefers-color-scheme: dark.
    const media = new AtRule({ name: "media", params: "(prefers-color-scheme: dark)" });
    root.walkRules((rule) => {
      if (!/\.dark(?![\w\\-])/.test(rule.selector)) return;
      const sels = splitSelectors(rule.selector);
      const sys = rule.clone({ selector: sels.map((x) => x.replace(/\.dark(?![\w\\-])/g, SYSTEM)).join(",\n") });
      rule.selector = sels.map((x) => x.replace(/\.dark(?![\w\\-])/g, DARK)).join(",\n");
      if (rule.parent?.type === "root") media.append(sys);
    });
    if (media.nodes?.length) root.append(media);
    // 4. Tokens live on the agent root, not the document: the app's own variables on <html> (its fonts) stay as they
    //    are, and the root's font class defines --font-inter on the same element. Pop-overs portal inside it.
    root.walkRules((rule) => {
      rule.selector = splitSelectors(rule.selector)
        .map((x) => (x === ":host" ? null : x.replace(/^(:root(?:\[[^\]]*\])*)$/, (_, r) => (r === ":root" ? ".agent-root" : `${r} .agent-root`))))
        .filter(Boolean)
        .join(",\n");
      if (!rule.selector) rule.remove();
    });
  },
});
agentScope.postcss = true;

export default {
  plugins: [["@tailwindcss/postcss", {}], agentScope],
};
