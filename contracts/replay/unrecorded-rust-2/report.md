# Replay unrecorded-rust-2

156/177 passed (88.14%)

| Area | Passed | Total |
|---|---:|---:|
| abm | 96 | 102 |
| connections | 3 | 8 |
| outbound | 13 | 13 |
| pages-routes | 25 | 26 |
| pr | 19 | 28 |

## Known differences waiting for approval


## Approved known differences

- GET /api/outbound/summary `$.connections.instantly`: 0 cases. Node bug, not copied: outbound settings are saved read-merge-write with a per-process cache, so a worker write can put back an old copy and a disconnected tool shows connected again Approved by owner (parked, look again after the move) on 2026-12-18.
- GET /api/outbound/summary `$.needs.length`: 0 cases. Node bug, not copied: outbound settings are saved read-merge-write with a per-process cache, so a worker write can put back an old copy and a disconnected tool shows connected again Approved by owner (parked, look again after the move) on 2026-12-18.
- GET /api/outbound/setup `$.connections.instantly`: 0 cases. Node bug, not copied: outbound settings are saved read-merge-write with a per-process cache, so a worker write can put back an old copy and a disconnected tool shows connected again Approved by owner (parked, look again after the move) on 2026-12-18.
- GET /api/abm/lp/ebooks/[id]/pdf `$`: 0 cases. Rust draws the e-book PDF with its own renderer: same pages, different bytes Approved by owner on 2026-12-19.
- GET /api/abm/lp/pages/[id]/share `$`: 0 cases. Rust draws the share picture (PNG) with its own renderer: same picture, different bytes Approved by owner on 2026-12-19.
- GET /api/abm/oneads/[id]/preview `$`: 0 cases. Rust draws the ad preview (JPEG) with its own renderer: same picture, different bytes Approved by owner on 2026-12-19.
- GET /api/abm/p `$`: 0 cases. Node bug, not copied: a zero byte in the address makes the database refuse the lookup and Node answers 503; Rust answers 200 with no swaps Approved by owner on 2026-12-19.
- GET /api/abm/p `cache-control`: 0 cases. Same Node 503 as above: Rust's normal answer carries the usual cache header Approved by owner on 2026-12-19.
- GET /api/abm/p `$.marks`: 0 cases. Same Node 503 as above: Rust's normal answer includes the (empty) marks list Approved by owner on 2026-12-19.
- POST /api/outbound/find-accounts `$.error`: 0 cases. Node shows the raw database message 'Expected a row, got none' for a missing table; Rust says 'Not found' Approved by owner on 2026-12-19.
- DELETE /api/outbound/rows `$.error`: 0 cases. Node shows the raw database message 'Expected a row, got none' for a missing table; Rust says 'Table not found in this workspace' Approved by owner on 2026-12-19.
- POST /api/outbound/runs `$.error`: 0 cases. Node shows the raw database message 'Expected a row, got none' for a missing table; Rust says 'Table not found in this workspace' Approved by owner on 2026-12-19.
- GET /api/outbound/tables/[id] `$*`: 0 cases. Timing only, these two recorded reads come straight after starting a run: Rust answers before Node's worker has moved the cells on (queued/running vs running/error); checked by hand that the cells reach the same error a moment later Approved by owner on 2026-12-19.
- GET /api/outbound/plays/[id]/trace `$*`: 0 cases. Race, both answers correct: a run cancelled straight after it starts; in the recording Node's worker had already taken the cell (Running), Rust's hadn't, so the cancel stopped it (Not run yet) Approved by owner on 2026-12-19.
- GET /api/outbound/hooks/table/[token] `$*`: 0 cases. Same race as case 415: the cancelled cell never ran on Rust, so its value (company_label) is absent instead of filled in Approved by owner on 2026-12-19.

## 4: POST /api/connections/nango/webhook — body $

Case 52

Recorded: `Bad body`

Live: `Bad signature`

## 4: POST /api/connections/nango/webhook — status $

Case 52

Recorded: `400`

Live: `401`

## 4: GET /api/pr/requests — body $.counts.fit

Case 154

Recorded: `0`

Live: `1`

## 3: POST /api/connections/nango/webhook — header content-type

Case 53

Recorded: `None`

Live: `Some("text/plain;charset=UTF-8")`

## 3: POST /api/pr/requests/[id]/send — body $.error

Case 161

Recorded: `"Needs a real customer result · add one in Brain or edit it out"`

Live: `"Draft an answer first"`

## 3: POST /api/pr/requests/[id]/send — status $

Case 161

Recorded: `422`

Live: `409`

## 2: GET /api/pr/requests — body $.requests.length

Case 154

Recorded: `0`

Live: `1`

## 2: GET /api/pr/requests — body $.requests[0].draftError

Case 159

Recorded: `null`

Live: `"That didn't work this time. Try again."`

## 2: GET /api/pr/requests — body $.requests[0].draftState

Case 159

Recorded: `"writing"`

Live: `"failed"`

## 2: POST /api/pr/requests/[id]/send — body $.answer

Case 163

Recorded: `"We moved every contract out of spreadsheets last year. Renewals stopped slipping because each contract now has an owner and a reminder."`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.canReply

Case 163

Recorded: `true`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.criteria

Case 163

Recorded: `["Founder, COO or head of legal operations at a B2B company"]`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.deadline

Case 163

Recorded: `"2026-12-30T22:00:00.000Z"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.draftError

Case 163

Recorded: `null`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.draftState

Case 163

Recorded: `null`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.facts

Case 163

Recorded: `[]`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.fit

Case 163

Recorded: `21`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.flags

Case 163

Recorded: `[]`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.format

Case 163

Recorded: `"quote"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.hidden

Case 163

Recorded: `false`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.id

Case 163

Recorded: `"pr_95cdd2bc82dd7d24f0fa"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.journalist

Case 163

Recorded: `"Dana Whitfield"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.outlet

Case 163

Recorded: `"Contract Weekly"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.reasons

Case 163

Recorded: `{"line":"Missing: Founder, COO or head of legal operations at a B2B company","topic":"Partly your field","unsure":[],"missing":["Founder, COO or head of legal operations at a B2B company"],"qualifies":[]}`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.sentAt

Case 163

Recorded: `"2026-12-19T11:22:27.554Z"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.source

Case 163

Recorded: `"HARO"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.status

Case 163

Recorded: `"sent"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.topic

Case 163

Recorded: `"Founders who replaced spreadsheets with contract software"`

Live: `<missing>`

## 2: POST /api/pr/requests/[id]/send — body $.wants

Case 163

Recorded: `"I'm writing about how growing B2B companies move contract management out of spreadsheets and shared drives. Looking for founders or heads of legal ops who made the switch and can share what changed."`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubv7rw0.headline

Case 2

Recorded: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubv7rw0.sub

Case 2

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubv7vg3.headline

Case 5

Recorded: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubv7vg3.sub

Case 5

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubvidu0.headline

Case 2

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubvidu0.sub

Case 2

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubvjd13.headline

Case 5

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubvjd13.sub

Case 5

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubv7rw0.headline

Case 4

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubv7rw0.sub

Case 4

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubvidu0.headline

Case 4

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubvidu0.sub

Case 4

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubv7rw0.headline

Case 20

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubv7rw0.sub

Case 20

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubvidu0.headline

Case 20

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubvidu0.sub

Case 20

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages/[id]/crm — body $.error

Case 57

Recorded: `<missing>`

Live: `"Connect HubSpot first (Connections), then send the links"`

## 1: POST /api/abm/lp/pages/[id]/crm — body $.sent

Case 57

Recorded: `1`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/crm — body $.skipped

Case 57

Recorded: `1`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/crm — status $

Case 57

Recorded: `200`

Live: `409`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubv7rw0.headline

Case 3

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubv7rw0.sub

Case 3

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubvidu0.headline

Case 3

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubvidu0.sub

Case 3

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: GET /api/connections/crm — body $.crms.hubspot

Case 56

Recorded: `{"status":"new","enabled":true,"at":null,"error":null,"accounts":0,"deals":0,"connected":true}`

Live: `<missing>`

## 1: GET /api/connections/crm — body $.ready

Case 56

Recorded: `true`

Live: `false`

## 1: GET /api/pr/requests — body $.counts.sent

Case 165

Recorded: `1`

Live: `0`

## 1: GET /api/pr/requests — body $.requests[0].answer

Case 160

Recorded: `"We moved our contract records out of shared spreadsheets last year. The biggest change was that renewals stopped slipping, because every contract now has an owner and a reminder. Our legal team reviews new terms in one place instead of chasing email threads."`

Live: `null`

## 1: GET /api/pr/requests — body $.requests[0].facts

Case 160

Recorded: `[]`

Live: `<missing>`

## 1: GET /api/pr/requests — body $.requests[0].fit

Case 156

Recorded: `null`

Live: `21`

## 1: GET /api/pr/requests — body $.requests[0].reasons

Case 156

Recorded: `null`

Live: `{"line":"Missing: Founder, COO or head of legal operations at a B2B company","topic":"Partly your field","unsure":[],"missing":["Founder, COO or head of legal operations at a B2B company"],"qualifies":[]}`

## 1: GET /api/pr/requests — body $.requests[0].status

Case 160

Recorded: `"drafted"`

Live: `"open"`

## 1: POST /api/pr/requests/[id]/send — body $.already

Case 164

Recorded: `true`

Live: `<missing>`

## 1: GET /lp-site/[host]/[[...path]] — body title

Case 21

Recorded: `Some("[What you sell], without the busywork · Your company")`

Live: `None`

## 1: GET /lp-site/[host]/[[...path]] — header cache-control

Case 21

Recorded: `Some("public, max-age=60, s-maxage=300, stale-while-revalidate=600")`

Live: `Some("public, max-age=3600")`

## 1: GET /lp-site/[host]/[[...path]] — header content-type

Case 21

Recorded: `Some("text/html;charset=utf-8")`

Live: `None`

## 1: GET /lp-site/[host]/[[...path]] — header location

Case 21

Recorded: `None`

Live: `Some("/resources/acme-unrecorded-1797679344577-moved")`

## 1: GET /lp-site/[host]/[[...path]] — status $

Case 21

Recorded: `200`

Live: `301`
