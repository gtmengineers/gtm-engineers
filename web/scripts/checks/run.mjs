// Runs the TypeScript checks in this folder (no test runner in web/): each is bundled with esbuild and run with node.
// Run: npm run check:merge
import { build } from "esbuild";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const dir = import.meta.dirname;
const LIMIT = 120_000;   // per check: one that never ends is stopped and named
const only = process.argv.slice(2);
const out = mkdtempSync(join(tmpdir(), "web-checks-"));
let failed = 0;
try {
  for (const f of readdirSync(dir).filter((f) => f.endsWith(".check.ts") && (!only.length || only.some((o) => f.includes(o))))) {
    const js = join(out, f.replace(/\.ts$/, ".mjs"));
    await build({ entryPoints: [join(dir, f)], bundle: true, platform: "node", format: "esm", outfile: js, logLevel: "error",
      alias: { "@": join(dir, "..", "..", "src") },
      // Vite's file lists (the other languages) are empty here: the checks run in English.
      define: { "import.meta.glob": "noGlob" }, banner: { js: "const noGlob = () => ({});" } });
    try { execFileSync(process.execPath, [js], { stdio: "inherit", timeout: LIMIT, killSignal: "SIGKILL" }); }
    catch (e) { failed++; console.error(e.code === "ETIMEDOUT" ? `FAILED: ${f} hung: stopped after ${LIMIT / 1000} seconds (a timer or request still open?)` : `FAILED: ${f}`); }
  }
} finally { rmSync(out, { recursive: true, force: true }); }
process.exit(failed ? 1 : 0);
