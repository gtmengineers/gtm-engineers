// Node's careers-page job boards (pipeline/abm/job-boards.ts) on fixed inputs, for crates/areas/tests/job_boards_vectors.rs:
// which board a page links to (boardIn), and each board's feed read into roles (readBoard, on a fake web). Nothing calls out.
// Run from .pa-ref: PROVIDER_MODE=mock npx tsx <this file> <out.json>
import { writeFileSync } from "node:fs";
const J = await import(process.cwd() + "/pipeline/abm/job-boards.ts");

const pages = [
  `<a href="https://boards.greenhouse.io/acmeco/jobs/123">Jobs</a>`,
  `<iframe src="https://boards.greenhouse.io/embed/job_board?for=acme-co"></iframe>`,
  `<script src="https://boards-api.greenhouse.io/v1/boards/fernway/jobs"></script>`,
  `<a href="https://job-boards.eu.greenhouse.io/euco">EU</a>`,
  `<a href="https://jobs.lever.co/brightpath/abc">Lever</a>`,
  `<a href="https://jobs.eu.lever.co/eu.path">Lever EU</a>`,
  `<a href="https://jobs.ashbyhq.com/Big%20Co/xyz">Ashby</a>`,
  `<a href="https://apply.workable.com/tinyco/">Workable</a>`,
  `<a href="https://jobs.lever.co/jobs">not a slug</a>`,
  `<a href="https://boards.greenhouse.io/embed">embed only</a>`,
  `<a href="https://example.com/careers">none</a>`,
  ``,
];
const feeds: Record<string, string> = {
  greenhouse: JSON.stringify({ jobs: [{ title: " Account Executive ", absolute_url: "https://boards.greenhouse.io/a/jobs/1", first_published: "2026-12-01T10:00:00Z", location: { name: "NYC" } }, { title: "", absolute_url: "x" }, { title: "SDR", updated_at: "2026-11-30T00:00:00-05:00" }] }),
  lever: JSON.stringify([{ text: "Head of Sales", hostedUrl: "https://jobs.lever.co/b/1", createdAt: 1764547200000, categories: { location: "Remote" } }, { text: "Ops" }]),
  ashby: JSON.stringify({ jobs: [{ title: "RevOps Lead", jobUrl: "https://jobs.ashbyhq.com/c/1", publishedAt: "2026-12-10", location: "SF" }, { title: "Marketing", publishedAt: "not a date" }] }),
  workable: JSON.stringify({ jobs: [{ title: "Growth Manager", shortlink: "https://apply.workable.com/j/1", published_on: "2026-12-05", city: "Austin" }, { title: "Designer", url: "https://u", created_at: "2026-12-01" }] }),
  bad: "not json",
};
const boards = [] as any[];
for (const board of ["greenhouse", "lever", "ashby", "workable"]) {
  for (const body of [feeds[board]!, feeds.bad!, "{}"]) {
    J.setBoardFetch(async () => ({ ok: true, status: 200, text: body }));
    boards.push({ board, body, jobs: await J.readBoard(board, "slug x") });
  }
  J.setBoardFetch(async (url: string) => ({ ok: false, status: 404, text: url }));
  boards.push({ board, body: null, jobs: await J.readBoard(board, "slug x") });
}
const urls = [] as any[];
J.setBoardFetch(async (url: string) => { urls.push(url); return { ok: false, status: 404, text: "" }; });
for (const b of ["greenhouse", "lever", "ashby", "workable"]) await J.readBoard(b, "a b/c");
J.setBoardFetch(null);
writeFileSync(process.argv[2]!, JSON.stringify({ pages: pages.map((html) => ({ html, hit: J.boardIn(html) })), boards, urls }, null, 1));
