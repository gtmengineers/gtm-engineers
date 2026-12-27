// `cargo xtask parity <group>` runs this (after `pa up` and building Rust's server): Rust's server up, the group's
// check, everything it started stopped again, the result printed and saved next to the logs.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { check, startRust, stopAll } from "./lib.mjs";

const group = process.argv[2];
let code = 0;
// A whole check never runs past 20 minutes: the lock is shared by every worktree.
const limit = setTimeout(() => { console.error(`parity ${group}: stopped after 20 minutes`); stopAll(); process.exit(1); }, 20 * 60_000);
limit.unref();
try {
  await startRust();
  const r = await check(group);
  const text = [...r.lines, `${group}: ${r.checks} checks, ${r.diffs} differences`].join("\n");
  writeFileSync(join(process.env.PARITY_OUT, `${group}.txt`), `${text}\n`);
  console.log(text);
  code = r.diffs ? 2 : 0;
} catch (e) {
  console.error(`parity ${group}: ${e.stack ?? e}`);
  code = 1;
} finally {
  stopAll();
}
process.exit(code);
