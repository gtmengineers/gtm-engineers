# Replay gateway

8176/8209 passed (99.60%)

| Area | Passed | Total |
|---|---:|---:|
| abm | 549 | 571 |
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
| outbound | 540 | 541 |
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

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.ads[0].content

Case 152

Recorded: `"7vy84WvF0ik"`

Live: `"wJIwCrjgacs"`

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

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsgzuckh.headline

Case 152

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsgzuckh.sub

Case 152

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsgzuyjk.headline

Case 337

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsgzuyjk.sub

Case 337

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsgzvi7n.headline

Case 553

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxsgzvi7n.sub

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

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsfjrnqh.headline

Case 155

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsfjrnqh.sub

Case 155

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsgzuckh.headline

Case 155

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsgzuckh.sub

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

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsgzuckh.headline

Case 117

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsgzuckh.sub

Case 117

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsgzuyjk.headline

Case 336

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsgzuyjk.sub

Case 336

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsgzvi7n.headline

Case 550

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxsgzvi7n.sub

Case 550

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.headline

Case 118

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.sub

Case 118

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsgzuckh.headline

Case 118

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsgzuckh.sub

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

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsgzuckh.headline

Case 121

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsgzuckh.sub

Case 121

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsgzvi7n.headline

Case 552

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxsgzvi7n.sub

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

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxsgzuckh.headline

Case 120

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxsgzuckh.sub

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

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsgzuckh.headline

Case 139

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsgzuckh.sub

Case 139

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.ads[0].content

Case 140

Recorded: `"7vy84WvF0ik"`

Live: `"wJIwCrjgacs"`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.ads[0].link

Case 140

Recorded: `"http://localhost:3300/lp/lp_heAVQT54Mkk?utm_source=other&utm_medium=paid&utm_campaign=acme-test-ad&utm_content=7vy84WvF0ik"`

Live: `"http://localhost:3300/lp/lp_IoVTcIndM8A?utm_source=other&utm_medium=paid&utm_campaign=acme-test-ad&utm_content=wJIwCrjgacs"`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsfjrnqh.headline

Case 140

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsfjrnqh.sub

Case 140

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsgzuckh.headline

Case 140

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxsgzuckh.sub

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

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsgzuckh.headline

Case 129

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsgzuckh.sub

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

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsgzuckh.headline

Case 130

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxsgzuckh.sub

Case 130

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.ads[0].content

Case 195

Recorded: `"7vy84WvF0ik"`

Live: `"wJIwCrjgacs"`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsfjrnqh.headline

Case 195

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsfjrnqh.sub

Case 195

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsgzuckh.headline

Case 195

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsgzuckh.sub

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

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsgzuckh.headline

Case 131

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxsgzuckh.sub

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

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxsgzuckh.headline

Case 142

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxsgzuckh.sub

Case 142

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.values.smxsfjrnqh.sub

Case 145

Recorded: `"A 20-minute demo for Acme Test."`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.values.smxsgzuckh.sub

Case 145

Recorded: `<missing>`

Live: `"A 20-minute demo for Acme Test."`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.why.smxsfjrnqh.sub

Case 145

Recorded: `"Tags"`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.why.smxsgzuckh.sub

Case 145

Recorded: `<missing>`

Live: `"Tags"`

## 1: POST /api/access/members — body $.url

Case 208

Recorded: `"http://localhost:3620/join?t=2WsgPJ88T7cFEYBAINmOCMOXs4-LGTQP"`

Live: `"http://localhost:50217/join?t=P7vVDNVF6w9A5m-xgS3X9DooX0DC539G"`

## 1: GET /api/agent-access — body $.mcpUrl

Case 248

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://127.0.0.1:50117/api/mcp"`

## 1: POST /api/mcp — body $.result.content[0].text

Case 354

Recorded: `"[\n  {\n    \"id\": \"197a263b-96de-4407-b4c4-dba9a77f3490\",\n    \"name\": \"ABM accounts\",\n    \"created_at\": \"2026-12-18T03:29:55.776Z\",\n    \"row_count\": 0\n  }\n]"`

Live: `"[\n  {\n    \"id\": \"f498053d-1b29-4ee1-94ce-eefedb509544\",\n    \"name\": \"ABM accounts\",\n    \"created_at\": \"2026-12-18T04:10:25.354Z\",\n    \"row_count\": 0\n  }\n]"`

## 1: GET /api/oauth/meta/[kind] — body $.authorization_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/oauth/authorize"`

Live: `"http://127.0.0.1:50117/oauth/authorize"`

## 1: GET /api/oauth/meta/[kind] — body $.authorization_servers[0]

Case 362

Recorded: `"http://127.0.0.1:3621"`

Live: `"http://127.0.0.1:50117"`

## 1: GET /api/oauth/meta/[kind] — body $.issuer

Case 363

Recorded: `"http://127.0.0.1:3621"`

Live: `"http://127.0.0.1:50117"`

## 1: GET /api/oauth/meta/[kind] — body $.registration_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/api/oauth/register"`

Live: `"http://127.0.0.1:50117/api/oauth/register"`

## 1: GET /api/oauth/meta/[kind] — body $.resource

Case 362

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://127.0.0.1:50117/api/mcp"`

## 1: GET /api/oauth/meta/[kind] — body $.token_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/api/oauth/token"`

Live: `"http://127.0.0.1:50117/api/oauth/token"`

## 1: GET /api/outbound/plays/[id] — body $.webhook_url

Case 513

Recorded: `"http://localhost:3620/api/outbound/hooks/9da85785004db21ee20ad6b6"`

Live: `"http://localhost:50217/api/outbound/hooks/49b810fbc78cd20643e9fef9"`

## 1: GET /api/running — body $.items.length

Case 647

Recorded: `0`

Live: `1`

## 1: GET /api/skills — body $.mcpUrl

Case 715

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://127.0.0.1:50117/api/mcp"`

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
