# Replay rust-tasks

8173/8209 passed (99.56%)

| Area | Passed | Total |
|---|---:|---:|
| abm | 548 | 571 |
| access | 374 | 375 |
| account | 717 | 717 |
| activity | 4 | 4 |
| ads | 35 | 35 |
| agent-access | 2 | 3 |
| ai | 395 | 395 |
| alerts | 1 | 1 |
| ask | 12 | 12 |
| brand | 6 | 6 |
| competitors | 30 | 30 |
| connect | 3 | 3 |
| connections | 395 | 395 |
| content | 3 | 3 |
| health | 2 | 2 |
| imports | 6 | 6 |
| infographics | 7 | 7 |
| lp | 9 | 9 |
| mcp | 6 | 7 |
| meta | 359 | 359 |
| oauth | 12 | 14 |
| org | 4 | 4 |
| outbound | 538 | 541 |
| pages | 2634 | 2634 |
| pages-routes | 32 | 33 |
| plays | 4 | 4 |
| pr | 53 | 53 |
| providers | 3 | 3 |
| results | 6 | 6 |
| running | 2 | 3 |
| schedules | 7 | 7 |
| search | 61 | 61 |
| site | 9 | 9 |
| skills | 6 | 7 |
| social | 10 | 10 |
| state | 1482 | 1482 |
| swipe | 7 | 7 |
| todo | 361 | 361 |
| tools | 5 | 6 |
| usage | 5 | 6 |
| v1 | 9 | 9 |
| wh | 4 | 4 |
| write | 5 | 5 |

## Known differences waiting for approval


## Approved known differences

- GET /api/outbound/summary `$.connections.instantly`: 124 cases. Node bug, not copied: outbound settings are saved read-merge-write with a per-process cache, so a worker write can put back an old copy and a disconnected tool shows connected again Approved by owner (parked, look again after the move) on 2026-12-18.
- GET /api/outbound/summary `$.needs.length`: 124 cases. Node bug, not copied: outbound settings are saved read-merge-write with a per-process cache, so a worker write can put back an old copy and a disconnected tool shows connected again Approved by owner (parked, look again after the move) on 2026-12-18.
- GET /api/outbound/setup `$.connections.instantly`: 0 cases. Node bug, not copied: outbound settings are saved read-merge-write with a per-process cache, so a worker write can put back an old copy and a disconnected tool shows connected again Approved by owner (parked, look again after the move) on 2026-12-18.
- GET /api/abm/lp/ebooks/[id]/pdf `$`: 1 cases. Rust draws the e-book PDF with its own renderer: same pages, different bytes Approved by owner on 2026-12-19.
- GET /api/abm/lp/pages/[id]/share `$`: 1 cases. Rust draws the share picture (PNG) with its own renderer: same picture, different bytes Approved by owner on 2026-12-19.
- GET /api/abm/oneads/[id]/preview `$`: 1 cases. Rust draws the ad preview (JPEG) with its own renderer: same picture, different bytes Approved by owner on 2026-12-19.
- GET /api/abm/p `$`: 1 cases. Node bug, not copied: a zero byte in the address makes the database refuse the lookup and Node answers 503; Rust answers 200 with no swaps Approved by owner on 2026-12-19.
- GET /api/abm/p `cache-control`: 1 cases. Same Node 503 as above: Rust's normal answer carries the usual cache header Approved by owner on 2026-12-19.
- GET /api/abm/p `$.marks`: 1 cases. Same Node 503 as above: Rust's normal answer includes the (empty) marks list Approved by owner on 2026-12-19.
- POST /api/outbound/find-accounts `$.error`: 1 cases. Node shows the raw database message 'Expected a row, got none' for a missing table; Rust says 'Not found' Approved by owner on 2026-12-19.
- DELETE /api/outbound/rows `$.error`: 1 cases. Node shows the raw database message 'Expected a row, got none' for a missing table; Rust says 'Table not found in this workspace' Approved by owner on 2026-12-19.
- POST /api/outbound/runs `$.error`: 1 cases. Node shows the raw database message 'Expected a row, got none' for a missing table; Rust says 'Table not found in this workspace' Approved by owner on 2026-12-19.
- GET /api/outbound/tables/[id] `$*`: 21 cases. Timing only, these two recorded reads come straight after starting a run: Rust answers before Node's worker has moved the cells on (queued/running vs running/error); checked by hand that the cells reach the same error a moment later Approved by owner on 2026-12-19.

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsfjrnqh.headline

Case 152

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsfjrnqh.sub

Case 152

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsfjs9uk.headline

Case 337

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsfjs9uk.sub

Case 337

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsfjstqn.headline

Case 553

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsfjstqn.sub

Case 553

Recorded: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

Live: `<missing>`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu9v6gdh.headline

Case 152

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu9v6gdh.sub

Case 152

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu9v6p4k.headline

Case 337

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu9v6p4k.sub

Case 337

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu9v73qn.headline

Case 553

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu9v73qn.sub

Case 553

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

## 1: GET /a/[asset]/[edition] — body title

Case 569

Recorded: `Some("Acme Test public guide 1797564598174")`

Live: `Some("Not found")`

## 1: GET /a/[asset]/[edition] — header cache-control

Case 569

Recorded: `Some("private, max-age=300")`

Live: `None`

## 1: GET /a/[asset]/[edition] — status $

Case 569

Recorded: `200`

Live: `404`

## 1: GET /api/abm/assets — body $.assets[0].draftError

Case 43

Recorded: `"Waiting for the AI · set AI_API_KEY and AI_MODEL to carry on"`

Live: `null`

## 1: GET /api/abm/assets — body $.assets[0].drafting

Case 43

Recorded: `"waiting_ai"`

Live: `"writing"`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsfjrnqh.headline

Case 155

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsfjrnqh.sub

Case 155

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxu9v6gdh.headline

Case 155

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxu9v6gdh.sub

Case 155

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsfjrnqh.headline

Case 117

Recorded: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsfjrnqh.sub

Case 117

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsfjs9uk.headline

Case 336

Recorded: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsfjs9uk.sub

Case 336

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsfjstqn.headline

Case 550

Recorded: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsfjstqn.sub

Case 550

Recorded: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu9v6gdh.headline

Case 117

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu9v6gdh.sub

Case 117

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu9v6p4k.headline

Case 336

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu9v6p4k.sub

Case 336

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu9v73qn.headline

Case 550

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu9v73qn.sub

Case 550

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

## 1: GET /api/abm/lp/pages/[id] — body $.links.ac_c8d0e5242eff25cdec

Case 118

Recorded: `"http://localhost:3300/lp/lp_heAVQT54Mkk?a=u_5x3WuT_jvK.D1hkujZkj-j-DNqJ"`

Live: `"http://localhost:3300/lp/lp_kpZ9SVS06ZY?a=XyqQIpTOamIZ.bYtUh-EdzhJ5f8DH"`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.headline

Case 118

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.sub

Case 118

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxu9v6gdh.headline

Case 118

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxu9v6gdh.sub

Case 118

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.headline

Case 121

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.sub

Case 121

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsfjstqn.headline

Case 552

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsfjstqn.sub

Case 552

Recorded: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu9v6gdh.headline

Case 121

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu9v6gdh.sub

Case 121

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu9v73qn.headline

Case 552

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu9v73qn.sub

Case 552

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.headline

Case 120

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.sub

Case 120

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxu9v6gdh.headline

Case 120

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxu9v6gdh.sub

Case 120

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsfjrnqh.headline

Case 139

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsfjrnqh.sub

Case 139

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu9v6gdh.headline

Case 139

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu9v6gdh.sub

Case 139

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsfjrnqh.headline

Case 140

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsfjrnqh.sub

Case 140

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu9v6gdh.headline

Case 140

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu9v6gdh.sub

Case 140

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsfjrnqh.headline

Case 129

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsfjrnqh.sub

Case 129

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu9v6gdh.headline

Case 129

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu9v6gdh.sub

Case 129

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsfjrnqh.headline

Case 130

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsfjrnqh.sub

Case 130

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu9v6gdh.headline

Case 130

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu9v6gdh.sub

Case 130

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsfjrnqh.headline

Case 195

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsfjrnqh.sub

Case 195

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu9v6gdh.headline

Case 195

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu9v6gdh.sub

Case 195

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsfjrnqh.headline

Case 131

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsfjrnqh.sub

Case 131

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu9v6gdh.headline

Case 131

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu9v6gdh.sub

Case 131

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxsfjrnqh.headline

Case 142

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxsfjrnqh.sub

Case 142

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxu9v6gdh.headline

Case 142

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxu9v6gdh.sub

Case 142

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.values.smxsfjrnqh.sub

Case 145

Recorded: `"A 20-minute demo for Acme Test."`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.values.smxu9v6gdh.sub

Case 145

Recorded: `<missing>`

Live: `"A 20-minute demo for Acme Test."`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.why.smxsfjrnqh.sub

Case 145

Recorded: `"Tags"`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.why.smxu9v6gdh.sub

Case 145

Recorded: `<missing>`

Live: `"Tags"`

## 1: POST /api/access/members — body $.url

Case 208

Recorded: `"http://localhost:3620/join?t=2WsgPJ88T7cFEYBAINmOCMOXs4-LGTQP"`

Live: `"http://localhost:3300/join?t=6PHeOx305sSHygORtN6cX5FyhcLwG7np"`

## 1: GET /api/agent-access — body $.mcpUrl

Case 248

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://localhost:3300/api/mcp"`

## 1: POST /api/mcp — body $.result.content[0].text

Case 354

Recorded: `"[\n  {\n    \"id\": \"197a263b-96de-4407-b4c4-dba9a77f3490\",\n    \"name\": \"ABM accounts\",\n    \"created_at\": \"2026-12-18T03:29:55.776Z\",\n    \"row_count\": 0\n  }\n]"`

Live: `"[\n  {\n    \"id\": \"2369b007-88d9-4974-a34d-1332426e7bef\",\n    \"name\": \"ABM accounts\",\n    \"row_count\": 0,\n    \"created_at\": \"2026-12-19T10:26:23.587216+00:00\"\n  }\n]"`

## 1: GET /api/oauth/meta/[kind] — body $.authorization_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/oauth/authorize"`

Live: `"http://127.0.0.1:59127/oauth/authorize"`

## 1: GET /api/oauth/meta/[kind] — body $.authorization_servers[0]

Case 362

Recorded: `"http://127.0.0.1:3621"`

Live: `"http://127.0.0.1:59127"`

## 1: GET /api/oauth/meta/[kind] — body $.issuer

Case 363

Recorded: `"http://127.0.0.1:3621"`

Live: `"http://127.0.0.1:59127"`

## 1: GET /api/oauth/meta/[kind] — body $.registration_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/api/oauth/register"`

Live: `"http://127.0.0.1:59127/api/oauth/register"`

## 1: GET /api/oauth/meta/[kind] — body $.resource

Case 362

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://127.0.0.1:59127/api/mcp"`

## 1: GET /api/oauth/meta/[kind] — body $.token_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/api/oauth/token"`

Live: `"http://127.0.0.1:59127/api/oauth/token"`

## 1: GET /api/outbound/hooks/table/[token] — body $.rows[0].company_label

Case 449

Recorded: `"Acme Test"`

Live: `<missing>`

## 1: GET /api/outbound/plays/[id] — body $.webhook_url

Case 513

Recorded: `"http://localhost:3620/api/outbound/hooks/9da85785004db21ee20ad6b6"`

Live: `"http://localhost:3300/api/outbound/hooks/45cfe71b40ee3007f7647fbc"`

## 1: GET /api/outbound/plays/[id]/trace — body $.steps[0].result

Case 415

Recorded: `"Running"`

Live: `"Not run yet"`

## 1: GET /api/running — body $.items.length

Case 647

Recorded: `0`

Live: `1`

## 1: GET /api/skills — body $.mcpUrl

Case 715

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://localhost:3300/api/mcp"`

## 1: POST /api/tools — body $.ms

Case 755

Recorded: `1`

Live: `2`

## 1: GET /api/usage/history — body $

Case 764

Recorded: `When,Who,What,Result,Provider,Providers tried,Cost (USD)
<time>,Outbound engine,Outbound data (metered),,,,0.005000
<time>,Outbound engine,Outbound data (metered),,,,0.030000`

Live: `When,Who,What,Result,Provider,Providers tried,Cost (USD)`
