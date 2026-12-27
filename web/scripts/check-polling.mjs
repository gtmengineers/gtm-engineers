// Guard (Node's check:polling): every browser timer that can reach the server must pause while the tab is
// hidden. Use everyVisible() from lib/poll.ts; a raw setInterval( is allowed only for purely local timers, marked with
// `// local-only` on its line. Runs before every build.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const root = join(import.meta.dirname, "..", "src");
const skip = new Set([join(root, "lib", "poll.ts")]);
const bad = [];
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    if (name === "node_modules" || name.startsWith(".")) continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p);
    else if (/\.tsx?$/.test(name) && !skip.has(p)) {
      readFileSync(p, "utf8").split("\n").forEach((line, i) => {
        if (line.includes("setInterval(") && !line.includes("// local-only")) bad.push(`${relative(root, p)}:${i + 1}`);
      });
    }
  }
};
walk(root);
if (bad.length) {
  console.error(`Raw setInterval( found. Use everyVisible() from lib/poll.ts, or end the line with // local-only if it never touches the network:\n${bad.map((b) => `  ${b}`).join("\n")}`);
  process.exit(1);
}
console.log("check:polling ok");
