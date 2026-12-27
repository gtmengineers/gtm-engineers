// The changed server routes (step 4: the 137 changed routes): what the chat-first screens call, as owner,
// editor, viewer and signed out, with good and bad input. Each row: [who, path, body, wait, method].
import { readFileSync } from "node:fs";
export { people, redirect, mask } from "./common.mjs";
import { norm as common } from "./common.mjs";
/** Intended difference: a path with no route (the probes press each route's parent too) is the app's Next 404 page and
 *  Rust's JSON {"error":"Not found"}; both read as "not found" (the status is still compared). */
export const norm = (s) => common(s)
  .replace(/^"<!DOCTYPE html>.*This page could not be found.*"$/s, '"<not found>"')
  .replace(/^\{"error":"Not found"\}$/, '"<not found>"');
const paths = readFileSync(new URL("./probe-paths.txt", import.meta.url), "utf8").split("\n").filter(Boolean);
export const presses = () => paths.flatMap((p) => [
  ["o", p, undefined, null, "GET"], ["v", p, undefined, null, "GET"], ["x", p, undefined, null, "GET"],
  ["v", p, {}, null, "POST"],
]).concat([
  // Good and bad input on the new routes.
  ["o", "/api/plays/who", { team: true }, null, "POST"],
  ["o", "/api/plays/who", { team: false }, null, "POST"],
  ["o", "/api/ai", { action: "prefer", prefer: "claude" }, null, "POST"],
  ["o", "/api/ai", { action: "nope" }, null, "POST"],
  ["o", "/api/ai", { action: "key_save", provider: "anthropic", key: "short" }, null, "POST"],
  ["o", "/api/newsletter", { tool: "mailchimp", action: "push" }, null, "POST"],
  ["o", "/api/newsletter", { tool: "nope" }, null, "POST"],
  ["o", "/api/newsletter?what=report&tool=kit", undefined, null, "GET"],
  ["o", "/api/abm/lp/pictures", { creative: "nope" }, null, "POST"],
  ["o", "/api/abm/lp/pictures?id=nope", undefined, null, "DELETE"],
  ["o", "/api/abm/lp/pictures?id=00000000-0000-0000-0000-000000000000", undefined, null, "DELETE"],
]);
export const tables = {};
