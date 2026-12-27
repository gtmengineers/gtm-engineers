// A part of Search (a price, "Used N facts", a competitor's page) can show in any agent's screen, where Search's store
// isn't mounted. Reading a store there must never take the page down: twice in one night it did, and only
// once the work was finished, which no route sweep sees.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { createElement as h } from "react";
import { renderToString } from "react-dom/server.browser";
import { needWorkspace, useStore, useWorkspaceNeeded } from "../../src/lib/store/provider";
import { UsedFacts } from "../../src/components/used-facts";
import { usePrice } from "../../src/components/agent-search/ui";

// Read outside Search: an empty workspace, never a throw.
const Names = () => h("p", null, `rivals: ${useStore().competitors.length}`);
assert.match(renderToString(h(Names)), /rivals: 0/);
assert.match(renderToString(h(UsedFacts, { ids: ["f1", "f2"] })), /Used/);
const Price = () => h("p", null, usePrice("search.brief"));
renderToString(h(Price));

// Reading it asks the agent screens to load it.
needWorkspace();
const Needed = () => h("p", null, String(useWorkspaceNeeded()));
renderToString(h(Needed));

// No hook throws, or reads through a missing provider, when a component is shown somewhere new.
// Allowed: a context whose only readers are drawn by the provider in the same file.
const OWN = new Map([["src/components/agent-ui/base/context-menu/context-menu.tsx", "ContextMenu is only ever written inside its ContextMenuTrigger, in the same screen"], ["src/components/infographic-art.tsx", "useT is read only by the shapes InfographicArt draws inside its own provider"]]);
const root = join(process.cwd(), "src"); const bad: string[] = [];
const walk = (d: string): string[] => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(d, e.name)) : /\.tsx?$/.test(e.name) ? [join(d, e.name)] : []));
for (const f of walk(root)) {
  const name = f.slice(root.length - 3); if (OWN.has(name)) continue;
  const s = readFileSync(f, "utf8");
  for (const m of s.matchAll(/useContext\(([^()]*)\)/g)) {
    const next = s.slice(m.index + m[0].length, m.index + m[0].length + 220);
    if (/^!/.test(next) || /^[^}]*?\bthrow\b/.test(next)) bad.push(`${name}: ${s.slice(m.index, m.index + 90).split("\n")[0]}`);
  }
}
assert.deepEqual(bad, [], "a hook that throws without its provider: give it a safe value instead (lib/store/provider.tsx useStore)");

// Every agent's screens can load the workspace, and the ones that check a draft against it do.
const src = (p: string) => readFileSync(join(root, p), "utf8");
assert.match(src("app/agent/data-provider.tsx"), /<WorkspaceWhenNeeded>\{children\}<\/WorkspaceWhenNeeded>/);
assert.match(src("lib/gtm/hooks.ts"), /needWorkspace\(\)/);
console.log("outside Search: ok");
process.exit(0);
