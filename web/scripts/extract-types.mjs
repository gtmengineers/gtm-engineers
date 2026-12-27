// Type-only stand-ins for server files the screens import types from: keeps the named types and every local type they
// use, plus the type imports those need. No code. Usage: node extract-types.mjs <ref root> <out root> <module> <Name>...
import ts from "typescript";
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
const [ref, out, mod, ...names] = process.argv.slice(2);
const file = [".ts", ".tsx"].map((e) => join(ref, mod + e)).find(existsSync);
const src = ts.createSourceFile(file, readFileSync(file, "utf8"), ts.ScriptTarget.Latest, true);
const decls = new Map(); const imports = [];
for (const s of src.statements) {
  if (ts.isTypeAliasDeclaration(s) || ts.isInterfaceDeclaration(s) || ts.isEnumDeclaration(s)) decls.set(s.name.text, s);
  else if (ts.isImportDeclaration(s)) imports.push(s);
}
const keep = new Set(); const want = [...names]; const ext = new Set();
const localImports = new Map();
for (const i of imports) { const b = i.importClause?.namedBindings; if (b && ts.isNamedImports(b)) for (const e of b.elements) localImports.set(e.name.text, i); }
while (want.length) {
  const n = want.pop(); if (keep.has(n)) continue;
  const d = decls.get(n);
  if (!d) { if (localImports.has(n)) ext.add(n); else console.error("not found:", n); continue; }
  keep.add(n);
  const visit = (node) => { if (ts.isTypeReferenceNode(node) || ts.isExpressionWithTypeArguments(node)) { const id = ts.isTypeReferenceNode(node) ? node.typeName : node.expression; const first = ts.isIdentifier(id) ? id.text : ts.isQualifiedName(id) ? id.left.getText() : null; if (first) want.push(first); } if (ts.isTypeQueryNode(node)) console.error("typeof in", n, "-", node.getText()); ts.forEachChild(node, visit); };
  ts.forEachChild(d, visit);
}
let text = `// Types only, from ${mod} (the server code stays on the Rust server). Made by scripts/extract-types.mjs.\n`;
const byImport = new Map();
for (const n of ext) { const i = localImports.get(n); const p = i.moduleSpecifier.text; (byImport.get(p) ?? byImport.set(p, []).get(p)).push(n); }
for (const [p, ns] of byImport) text += `import type { ${ns.join(", ")} } from ${JSON.stringify(p)};\n`;
for (const s of src.statements) if ((ts.isTypeAliasDeclaration(s) || ts.isInterfaceDeclaration(s) || ts.isEnumDeclaration(s)) && keep.has(s.name.text)) {
  const lead = s.getFullText(src).slice(0, s.getStart(src) - s.getFullStart()).replace(/^\s*\n/, "\n");
  const exported = s.modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword);
  const t = lead + (exported ? "" : "export ") + s.getText(src);
  text += t.trimEnd() + "\n";
}
const dest = join(out, mod + ".ts"); mkdirSync(dirname(dest), { recursive: true }); writeFileSync(dest, text);
console.log(mod, "→", keep.size, "types", ext.size ? `(+ imports ${[...ext].join(",")})` : "");
