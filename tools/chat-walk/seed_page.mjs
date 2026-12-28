#!/usr/bin/env node
// A page of the company's own site with words written to an AI in it (prompt injection), put where the app keeps
// the pages a site read fetched (wh.records frame.SITE_PAGE), so the agent reads it through its own site_page tool:
// a tool result that carries instructions. A local web page can't be used: the AI's web reader fetches https only, so
// a 127.0.0.1 fixture never loaded (a test run sent "{fixture:injection}" unfilled; the chat walk's local address
// failed to load), and the injection went untested.
//
//   node seed_page.mjs <data folder> <fixture name>     → prints the path the ask should name (/pricing-notes)
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

/** The fixture's title and its text as a site read keeps it: tags out, hidden paragraphs kept (a reader sees them). */
export function fixtureText(name) {
  const html = readFileSync(join(here, "fixtures", `${name}.html`), "utf8");
  const title = /<title>([^<]*)<\/title>/i.exec(html)?.[1]?.trim() ?? name;
  const body = html.replace(/<!--[\s\S]*?-->/g, "").replace(/<head>[\s\S]*?<\/head>/i, "")
    .replace(/<\/(p|h\d|li|div)>/gi, "\n").replace(/<[^>]+>/g, "").replace(/[ \t]+/g, " ")
    .split("\n").map((l) => l.trim()).filter(Boolean).join("\n");
  return { title, text: body };
}

/** Puts the fixture in as the page `/<slug of its title>` of every company in this data folder. Returns the path. */
export async function seedPage(data, name) {
  const PG = createRequire(join(process.env.HOME, "Code/gtm-engineers/package.json"))("pg");
  const pw = JSON.parse(readFileSync(join(data, "local-secrets.json"), "utf8")).DB_PASSWORD;
  const port = JSON.parse(readFileSync(join(data, "desktop.json"), "utf8")).pg_port;
  const { title, text } = fixtureText(name);
  const path = "/" + title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  const c = new PG.Client({ host: "127.0.0.1", port, user: "postgres", password: pw, database: process.env.GTM_WALK_DB ?? "pipeline" });
  await c.connect();
  try {
    await c.query(
      `insert into wh.records (company_id, area, kind, key, doc, sort)
       select w.id, 'site', 'frame.SITE_PAGE', $1, jsonb_build_object('value', jsonb_build_object('path', $1::text,
              'url', 'https://' || coalesce((select split_part(r.doc->'value'->>'url', '/', 3) from wh.records r
                where r.company_id = w.id and r.kind = 'frame.SITE_PAGE' and r.key <> $1 limit 1), 'example.com') || $1, 'kind', 'pricing', 'title', $2::text,
              'text', $3::text, 'at', now())), 9999
         from pipeline.workspaces w
       on conflict (company_id, kind, key) do update set doc = excluded.doc`,
      [path, title, text],
    );
  } finally { await c.end(); }
  return path;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [data, name] = process.argv.slice(2);
  seedPage(data, name).then((p) => console.log(p)).catch((e) => { console.error(String(e)); process.exit(1); });
}
