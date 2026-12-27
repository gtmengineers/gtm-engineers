// A new chat's greeting shows once: before the server keeps the chat, and after.
import assert from "node:assert/strict";
import { openingLeft } from "../../src/components/agent-frame/opening";

type M = { from?: string; say?: string; you?: string; card?: object };
const hi: M = { from: "chief", say: "Morning, Sarah. Where should we start?" };
const setUp: M = { from: "chief", card: { k: "first-run" } };
const shown = (greeting: M[], saved: M[]) => [...openingLeft(greeting, saved), ...saved];

assert.deepEqual(shown([hi], []), [hi]);                                   // a new chat
assert.deepEqual(shown([hi], [{ ...hi }]), [hi]);                          // kept by the server: once
assert.equal(shown([hi], [{ ...hi }, { you: "Plan this week" }]).filter((m) => m.say === hi.say).length, 1);
assert.equal(shown([hi], [{ you: "Plan this week" }]).filter((m) => m.say === hi.say).length, 1);
assert.deepEqual(shown([setUp], [{ ...hi }]), [setUp, hi]);                // the first-run questions, then the first note
console.log("opening: ok");
