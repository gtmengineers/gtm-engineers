// Shared by the changed-routes groups (routes, routes-*): the people, the masks and the text that can't match
// between the two sides (company names, fresh keys and ids, times, page nonces, the side's own port).
export const people = { e: "editor-r@example.com", v: "viewer-r@example.com" };
export const redirect = "manual";
export async function mask(id, sql) {
  const [{ name }] = await sql(`select name from workspaces where id = $1`, [id]);
  return { name };
}
export const norm = (s) => s
  .replaceAll("127.0.0.1:3662", "127.0.0.1:3660")
  .replace(/nonce=\\"[^"\\]+\\"/g, "nonce")
  .replace(/\b(gtme|proof|lp|pg|ast|tbl|row|col|play|run|op|key|bud|req|rv|nl|ad|rc|set)_[A-Za-z0-9_-]{6,}/g, "$1_<id>")
  .replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:?\d\d)?/g, "<time>")
  .replace(/\/hooks\/(booking|table)\/[A-Za-z0-9_-]+/g, "/hooks/$1/<t>");
