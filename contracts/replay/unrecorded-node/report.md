# Replay unrecorded-node

167/177 passed (94.35%)

| Area | Passed | Total |
|---|---:|---:|
| abm | 97 | 102 |
| connections | 7 | 8 |
| outbound | 13 | 13 |
| pages-routes | 25 | 26 |
| pr | 25 | 28 |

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

## 2: GET /api/pr/requests — body $.counts.fit

Case 154

Recorded: `0`

Live: `1`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubbp240.headline

Case 2

Recorded: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubbp240.sub

Case 2

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubbp5l3.headline

Case 5

Recorded: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubbp5l3.sub

Case 5

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubd9rb0.headline

Case 2

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubd9rb0.sub

Case 2

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubda853.headline

Case 5

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxubda853.sub

Case 5

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubbp240.headline

Case 4

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubbp240.sub

Case 4

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubd9rb0.headline

Case 4

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxubd9rb0.sub

Case 4

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubbp240.headline

Case 20

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubbp240.sub

Case 20

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubd9rb0.headline

Case 20

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxubd9rb0.sub

Case 20

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubbp240.headline

Case 3

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubbp240.sub

Case 3

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubd9rb0.headline

Case 3

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxubd9rb0.sub

Case 3

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: GET /api/connections/crm — body $.crms.hubspot.at

Case 56

Recorded: `null`

Live: `"2026-12-19T11:08:36.222Z"`

## 1: GET /api/connections/crm — body $.crms.hubspot.status

Case 56

Recorded: `"new"`

Live: `"loading_history"`

## 1: GET /api/pr/requests — body $.requests.length

Case 154

Recorded: `0`

Live: `1`

## 1: GET /api/pr/requests — body $.requests[0].answer

Case 159

Recorded: `null`

Live: `"We moved our contract records out of shared spreadsheets last year. The biggest change was that renewals stopped slipping, because every contract now has an owner and a reminder. Our legal team reviews new terms in one place instead of chasing email threads."`

## 1: GET /api/pr/requests — body $.requests[0].draftState

Case 159

Recorded: `"writing"`

Live: `null`

## 1: GET /api/pr/requests — body $.requests[0].facts

Case 159

Recorded: `<missing>`

Live: `[]`

## 1: GET /api/pr/requests — body $.requests[0].status

Case 159

Recorded: `"open"`

Live: `"drafted"`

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

Live: `Some("/resources/acme-unrecorded-1797678433863-moved")`

## 1: GET /lp-site/[host]/[[...path]] — status $

Case 21

Recorded: `200`

Live: `301`
