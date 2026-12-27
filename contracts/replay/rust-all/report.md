# Replay rust-all

8165/8209 passed (99.46%)

| Area | Passed | Total |
|---|---:|---:|
| abm | 544 | 571 |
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
| outbound | 534 | 541 |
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

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu7c6w9h.headline

Case 152

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu7c6w9h.sub

Case 152

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu7c753k.headline

Case 337

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu7c753k.sub

Case 337

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu7c7jqn.headline

Case 553

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 2: POST /api/abm/lp/pages/[id]/publish — body $.page.parts.smxu7c7jqn.sub

Case 553

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

## 2: GET /api/outbound/tables/[id] — body $.rows[0].cells.broken_test_formula.status

Case 418

Recorded: `"running"`

Live: `"queued"`

## 2: GET /api/outbound/tables/[id] — body $.rows[1].cells.broken_test_formula.status

Case 418

Recorded: `"running"`

Live: `"queued"`

## 2: GET /api/outbound/tables/[id] — body $.rows[1].cells.company_label.data

Case 418

Recorded: `"Acme Test Two"`

Live: `null`

## 2: GET /api/outbound/tables/[id] — body $.rows[1].cells.company_label.display

Case 418

Recorded: `"Acme Test Two"`

Live: `""`

## 2: GET /api/outbound/tables/[id] — body $.rows[1].cells.company_label.status

Case 418

Recorded: `"done"`

Live: `"empty"`

## 2: GET /api/outbound/tables/[id] — body $.runs[1].done

Case 418

Recorded: `2`

Live: `0`

## 2: GET /api/outbound/tables/[id] — body $.stats.company_label.found

Case 418

Recorded: `2`

Live: `0`

## 2: GET /api/outbound/tables/[id] — body $.stats.company_label.ran

Case 418

Recorded: `2`

Live: `0`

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

## 1: GET /api/abm/lp/ebooks/[id]/pdf — body $

Case 108

Recorded: `JVBERi0xLjQKJeLjz9MKMSAwIG9iago8PCAvVHlwZSAvQ2F0YWxvZyAvUGFnZXMgMiAwIFIgPj4KZW5kb2JqCjIgMCBvYmoKPDwgL1R5cGUgL1BhZ2VzIC9LaWRzIFsxNiAwIFIgMTggMCBSXSAvQ291bnQgMiA+PgplbmRvYmoKMyAwIG9iago8PCAvTGVuZ3RoMSA1MjcwMCAvRmlsdGVyIC9GbGF0ZURlY29kZSAvTGVuZ3RoIDIxMzQyID4+CnN0cmVhbQp4nMTdB3wU1fs/+s85Z+bMngkBAoTQMrubkIQmLTQVIRZ6L9JrBEUEpAoiQqSriIjSLBQLKB1FVLBgx4oCAirCLhBExEVRECnJ3Wef0b9+v977/73+r9e919frbUiyZebMc55z5pkzGwgASSiAQt1O3erUTxsz9BEArwMYdMvIwaNbXVxzFSCqALc8eduIu289Um/pVcCQV4ESw4YNHTyk/q4+W4AxIQCN6AflZ3pZwJheAKoOGzl+UqOxX1YHxkwBah0acectgzF02rPA8l5ArcjIwZNGJ3XFeeCTJgBCowaPHNpgwYDhwCe9ANlv9J3jxkMBwGdb6fej`

Live: `JVBERi0xLjQKJeLjz9MKMSAwIG9iago8PCAvVHlwZSAvQ2F0YWxvZyAvUGFnZXMgMiAwIFIgPj4KZW5kb2JqCjIgMCBvYmoKPDwgL1R5cGUgL1BhZ2VzIC9LaWRzIFsxNiAwIFIgMTggMCBSXSAvQ291bnQgMiA+PgplbmRvYmoKMyAwIG9iago8PCAvTGVuZ3RoMSAxMTMyOCAvRmlsdGVyIC9GbGF0ZURlY29kZSAvTGVuZ3RoIDUzMjggPj4Kc3RyZWFtCnic7Zp5fFTlucef9zmHycKYfRKWEGYmmSxkz2QySSYLIfs+CQNZWQIkhD0EUFBEtKKCiAiIAlbrUrRqrQvuWLH14lqt7a1WRE1Ar8u1aCtVqmZyf++ZCQmbpffTe9s/TD7fed79fZ/3PM/znnNmSBDRaFpPCqXVT03NKFCXbUPJfjB77pKOnvDUGVFEIpLI59j8xWu61j/81C+I/PRE/s3dnR3zkt/++lGi0Hlon9WNAn2VPhb5W5CP6V6ycnX0zKvDkD+ASdTFy+Z2UMgXTqKo55H3XdKxuoffoT8SJbyK9salHUs6U15oWoD8Z0Q8qWfZipVYF/6Sxsj6`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsfjrnqh.headline

Case 155

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxsfjrnqh.sub

Case 155

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxu7c6w9h.headline

Case 155

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/landing — body $.page.parts.smxu7c6w9h.sub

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

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu7c6w9h.headline

Case 117

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu7c6w9h.sub

Case 117

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu7c753k.headline

Case 336

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu7c753k.sub

Case 336

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu7c7jqn.headline

Case 550

Recorded: `<missing>`

Live: `{"how":"claude","instruction":"An outcome headline that names the company and what they’d get. Under 10 words.","max":70}`

## 1: POST /api/abm/lp/pages — body $.page.parts.smxu7c7jqn.sub

Case 550

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for Founder."}`

## 1: GET /api/abm/lp/pages/[id] — body $.links.ac_c8d0e5242eff25cdec

Case 118

Recorded: `"http://localhost:3300/lp/lp_heAVQT54Mkk?a=u_5x3WuT_jvK.D1hkujZkj-j-DNqJ"`

Live: `"http://localhost:3300/lp/lp_ZpsFdBgeMwc?a=dfOuoGVucSsy.uYLZnVzLs339fXjk"`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.headline

Case 118

Recorded: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxsfjrnqh.sub

Case 118

Recorded: `{"how":"field","fallback":"A 20-minute demo for your team."}`

Live: `<missing>`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxu7c6w9h.headline

Case 118

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id] — body $.page.parts.smxu7c6w9h.sub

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

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu7c6w9h.headline

Case 121

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu7c6w9h.sub

Case 121

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu7c7jqn.headline

Case 552

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id] — body $.page.parts.smxu7c7jqn.sub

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

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxu7c6w9h.headline

Case 120

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PUT /api/abm/lp/pages/[id] — body $.page.parts.smxu7c6w9h.sub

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

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu7c6w9h.headline

Case 139

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu7c6w9h.sub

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

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu7c6w9h.headline

Case 140

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/ads — body $.page.parts.smxu7c6w9h.sub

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

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu7c6w9h.headline

Case 129

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: POST /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu7c6w9h.sub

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

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu7c6w9h.headline

Case 130

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PUT /api/abm/lp/pages/[id]/audience — body $.page.parts.smxu7c6w9h.sub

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

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu7c6w9h.headline

Case 195

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: DELETE /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu7c6w9h.sub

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

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu7c6w9h.headline

Case 131

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: PATCH /api/abm/lp/pages/[id]/audience/[vid] — body $.page.parts.smxu7c6w9h.sub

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

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxu7c6w9h.headline

Case 142

Recorded: `<missing>`

Live: `{"how":"claude","max":70,"instruction":"An outcome headline that names the company and what they’d get. Under 10 words."}`

## 1: GET /api/abm/lp/pages/[id]/results — body $.page.parts.smxu7c6w9h.sub

Case 142

Recorded: `<missing>`

Live: `{"how":"field","fallback":"A 20-minute demo for your team."}`

## 1: GET /api/abm/lp/pages/[id]/share — body $

Case 147

Recorded: `iVBORw0KGgoAAAANSUhEUgAABLAAAAJ2CAYAAABPQHtcAAAACXBIWXMAAAsTAAALEwEAmpwYAAAgAElEQVR4nOydh5cUVdbA/Ru+b7/d1XXNgq7ZNS4GDKiga46IAUXFhBEQs5gjqLgqooJiAAMoYEIRQRCVIGYQEaZnYBKTY/fMvO/ccht7OtWr6up+FX6/c+45ylS9qq6u7qr69b33bdFvwDrlJgAAAAAAAMJER2eP2liZIDgGgTsHNqTGRsLLY1BhFxuICpfHoNxhbIHAAgAAAAAAUKq+vsu4iCA4Bsgr/wg45FXCN/IKgQUAAAAAAKCU6u7uUZVVyBMEWrDOATKvkFcVEZFX5RVkYAEAAAAAAKjmlm7jMoLgGCCvzGddkXmV8KW8QmABAAAAAAAopaprKB9EoAVHoJF5hbyqiJi8QmABAAAAAEDkoXm7eSFDIK9MZ12ReZXwtbxCYAEAAAAAQORpaKB8EIEUDIlG5hXyqiKi8gqBBQAAAAAAkaanR9G83QdihkBekXllXjRV+FheIbAAAAAAACDStLaSfYU88r9AI/OKzKuKiMsrBBYAAAAAAESamk3m5QTBMUBe0fPK`

Live: `iVBORw0KGgoAAAANSUhEUgAABLAAAAJ2CAIAAADAIuwLAAExqElEQVR4Ae3AA6AkWZbG8f937o3IzKdyS2Oubdu2bdu2bdu2bWmMnpZKr54yMyLu+Xa3anqmhztr1a++2hvcyovm93/1QVx11VVXXXXVVVdd9T/SOPr8hcZVV/37mH8N8/+T+bcy/8NQueqqq6666qqrrrrqf7/l0lx11b+P+dcw/z+ZfyvzPw+Vq6666qqrrrrqqqv+l7NZrpKrrvp3MP8a5v8n829l/keictVVV1111VVXXXXV/3LLZdpcddW/mfnXMP8/mX8r8z8Vlauuuuqqq6666qqr/pdbrsxVV/1bmX8N8/+T+bcy/4NRueqqq6666qqrrrrqf7Nh9Diaq676NzH/Gub/J/NvZf5no3LVVVddddVVV1111f9mq6W56qp/E/OvYf5/Mv9W5n88KlddddVVV1111VVX/a9ls1wlV131r2f+Ncz/T+bfyvxvQOWqq6666qqrrrrqqv+1VmvbXHXVv5b51zD/P5l/K/O/BJWrrrrqqquuuuqqq/7XWq2Sq676VzL/Gub/J/NvZf73oHLVVVddddVVV111`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.values.smxsfjrnqh.sub

Case 145

Recorded: `"A 20-minute demo for Acme Test."`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.values.smxu7c6w9h.sub

Case 145

Recorded: `<missing>`

Live: `"A 20-minute demo for Acme Test."`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.why.smxsfjrnqh.sub

Case 145

Recorded: `"Tags"`

Live: `<missing>`

## 1: PUT /api/abm/lp/pages/[id]/versions/[accountId] — body $.version.why.smxu7c6w9h.sub

Case 145

Recorded: `<missing>`

Live: `"Tags"`

## 1: GET /api/abm/oneads/[id]/preview — body $

Case 91

Recorded: `/9j/2wBDAAQDAwMDAgQDAwMEBAQFBgoGBgUFBgwICQcKDgwPDg4MDQ0PERYTDxAVEQ0NExoTFRcYGRkZDxIbHRsYHRYYGRj/2wBDAQQEBAYFBgsGBgsYEA0QGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBj/wAARCAJzBLADASIAAhEBAxEB/8QAHQABAAIDAQEBAQAAAAAAAAAAAAIHBggJBQQDAf/EAFgQAQABAwMCBAIFBA0IBgYLAAABAgMEBQYRBxIIEyExQVEUFSIyYRhxgdQWFyM4QlJWV3SUlaHSCTNicpGys7Q0c3WCsdE2Y4SSpMIkNTc5U1V2g5Oi0//EABkBAQEBAQEBAAAAAAAAAAAAAAABAgMEBf/EACsRAQACAgEEAQMDBQEBAAAAAAABAgMREhMhMVEEFEFhIjKBM3GhsfBDRP/aAAwDAQACEQMRAD8A1RAfefPAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAEkUgAAAAAAAAAAAAAAAAAAAAAAA`

Live: `/9j/4AAQSkZJRgABAgAAAQABAAD/wAARCAJzBLADAREAAhEBAxEB/9sAQwAEAwMDAwIEAwMDBAQEBQYKBgYFBQYMCAkHCg4MDw4ODA0NDxEWEw8QFRENDRMaExUXGBkZGQ8SGx0bGB0WGBkY/9sAQwEEBAQGBQYLBgYLGBANEBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgY/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAEC`

## 1: GET /api/abm/p — body $.marks

Case 173

Recorded: `<missing>`

Live: `[]`

## 1: GET /api/abm/p — header cache-control

Case 173

Recorded: `None`

Live: `Some("public, max-age=180")`

## 1: GET /api/abm/p — status $

Case 173

Recorded: `503`

Live: `200`

## 1: POST /api/access/members — body $.url

Case 208

Recorded: `"http://localhost:3620/join?t=2WsgPJ88T7cFEYBAINmOCMOXs4-LGTQP"`

Live: `"http://localhost:3300/join?t=8GujJAM976Z7ILygX2jf6oVTDFDUFPVv"`

## 1: GET /api/agent-access — body $.mcpUrl

Case 248

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://localhost:3300/api/mcp"`

## 1: POST /api/mcp — body $.result.content[0].text

Case 354

Recorded: `"[\n  {\n    \"id\": \"197a263b-96de-4407-b4c4-dba9a77f3490\",\n    \"name\": \"ABM accounts\",\n    \"created_at\": \"2026-12-18T03:29:55.776Z\",\n    \"row_count\": 0\n  }\n]"`

Live: `"[\n  {\n    \"id\": \"519fd889-6a43-4af9-829f-ec18ced27ea6\",\n    \"name\": \"ABM accounts\",\n    \"row_count\": 0,\n    \"created_at\": \"2026-12-19T09:15:38.472945+00:00\"\n  }\n]"`

## 1: GET /api/oauth/meta/[kind] — body $.authorization_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/oauth/authorize"`

Live: `"http://127.0.0.1:54714/oauth/authorize"`

## 1: GET /api/oauth/meta/[kind] — body $.authorization_servers[0]

Case 362

Recorded: `"http://127.0.0.1:3621"`

Live: `"http://127.0.0.1:54714"`

## 1: GET /api/oauth/meta/[kind] — body $.issuer

Case 363

Recorded: `"http://127.0.0.1:3621"`

Live: `"http://127.0.0.1:54714"`

## 1: GET /api/oauth/meta/[kind] — body $.registration_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/api/oauth/register"`

Live: `"http://127.0.0.1:54714/api/oauth/register"`

## 1: GET /api/oauth/meta/[kind] — body $.resource

Case 362

Recorded: `"http://127.0.0.1:3621/api/mcp"`

Live: `"http://127.0.0.1:54714/api/mcp"`

## 1: GET /api/oauth/meta/[kind] — body $.token_endpoint

Case 363

Recorded: `"http://127.0.0.1:3621/api/oauth/token"`

Live: `"http://127.0.0.1:54714/api/oauth/token"`

## 1: POST /api/outbound/find-accounts — body $.error

Case 505

Recorded: `"Expected a row, got none"`

Live: `"Not found"`

## 1: GET /api/outbound/hooks/table/[token] — body $.rows[1].company_label

Case 449

Recorded: `"Acme Test Two"`

Live: `<missing>`

## 1: GET /api/outbound/plays/[id] — body $.webhook_url

Case 513

Recorded: `"http://localhost:3620/api/outbound/hooks/9da85785004db21ee20ad6b6"`

Live: `"http://localhost:3300/api/outbound/hooks/061b2641add2d0d236a22839"`

## 1: DELETE /api/outbound/rows — body $.error

Case 531

Recorded: `"Expected a row, got none"`

Live: `"Table not found in this workspace"`

## 1: POST /api/outbound/runs — body $.error

Case 413

Recorded: `"Expected a row, got none"`

Live: `"Table not found in this workspace"`

## 1: GET /api/outbound/tables/[id] — body $.rows[0].cells.broken_test_formula.display

Case 419

Recorded: `"Error"`

Live: `""`

## 1: GET /api/outbound/tables/[id] — body $.rows[0].cells.broken_test_formula.error

Case 419

Recorded: `"'contractMissingFunction' is not defined"`

Live: `null`

## 1: GET /api/outbound/tables/[id] — body $.rows[0].cells.company_label.data

Case 418

Recorded: `"Acme Test"`

Live: `null`

## 1: GET /api/outbound/tables/[id] — body $.rows[0].cells.company_label.display

Case 418

Recorded: `"Acme Test"`

Live: `""`

## 1: GET /api/outbound/tables/[id] — body $.rows[0].cells.company_label.status

Case 418

Recorded: `"done"`

Live: `"running"`

## 1: GET /api/outbound/tables/[id] — body $.rows[1].cells.broken_test_formula.display

Case 419

Recorded: `"Error"`

Live: `""`

## 1: GET /api/outbound/tables/[id] — body $.rows[1].cells.broken_test_formula.error

Case 419

Recorded: `"'contractMissingFunction' is not defined"`

Live: `null`

## 1: GET /api/outbound/tables/[id] — body $.runs[0].done

Case 419

Recorded: `2`

Live: `0`

## 1: GET /api/outbound/tables/[id] — body $.runs[0].status

Case 419

Recorded: `"done"`

Live: `"running"`

## 1: GET /api/outbound/tables/[id] — body $.stats.broken_test_formula.ran

Case 419

Recorded: `2`

Live: `0`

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
