// Sample words for landing-page designs and new sections. Each design carries one of eight neutral B2B subjects
// (analytics, security, hiring, finance, developer tools, logistics, marketing, support). Every company here is made up
// (no real brand, never the demo company); people are the sample faces in public/lp-photos (lib/lp-looks.ts
// `portraitOf`). The customer's own words come from the seed: see lib/lp-designs.ts. Pure; server and browser.

/** Made-up companies for logo strips, quotes and stories. */
export const FIRMS = ["Larkspur Labs", "Tallwood Health", "Quarry Lane", "Brightwater Bank", "Kestrel Freight", "Juniper Row", "Ironbark Systems", "Copperline",
  "Bluehaven Insurance", "Fieldstone Retail", "Saltbox Studio", "Ashgrove Partners", "Pinewick", "Silverpine Energy", "Cedar & Vale", "Marlow Robotics"];

export type Topic = {
  key: string;
  /** The product picture: its title, three numbers ("value | label"), six rows ("title | detail | flag | ok/warn/risk"),
   *  six calendar entries and four map sites (same row format). */
  shot: { title: string; kpis: string; rows: string; cal: string; sites: string };
  /** Four numbers ("value | label"). */
  stats: string;
  /** Six quotes ("words | Name · Title, Company"). */
  quotes: string;
  /** Six benefits ("Title | text | | point; point; point"). */
  benefits: string[];
  problem: [string, string];
  /** The sample customer story. */
  story: { co: string; title: string; accent: string; body: string; quote: string; who: string; stats: string; before: string; after: string; cases: string; start: string };
  /** Four speakers or authors ("Name | Title, Company"). */
  people: string;
  /** Rows for "us vs the old way" ("row | ✓ | –"). */
  compare: string;
  /** Three things a session or guide teaches. */
  learn: string;
  /** A guide: its title and four chapters ("Title | text | | point; point"). */
  guide: { title: string; chapters: string };
};

export const TOPICS: Record<string, Topic> = {
  analytics: {
    key: "analytics",
    shot: { title: "Weekly active accounts", kpis: "48,210 | Weekly active users\n37 | Dashboards shared\n99.9% | Data freshness",
      rows: "Q4 revenue dashboard | Refreshed 6 min ago | Live | ok\nChurn by cohort | Shared with 14 people | Live | ok\nTrial-to-paid funnel | Drop at step 3 | Look | warn\nUsage by plan | Owner on leave | Look | warn\nPricing page test | Sample too small | Risk | risk\nOld board deck | Source table missing | Risk | risk",
      cal: "Metrics review\nBoard deck sync\nCohort deep-dive\nPricing test readout\nData team standup\nQBR prep", sites: "Austin office | 1,200 dashboards | Live | ok\nDenver office | 3 reports stale | Look | warn\nBoston office | 1 broken source | Risk | risk\nSeattle office | All synced | Done | ok" },
    stats: "4x | Faster answers\n62% | Fewer data requests\n12 min | To a new dashboard\n1,900 | Questions answered a month",
    quotes: "We stopped arguing about whose numbers were right. | Sarah Chen · Head of Data, Larkspur Labs\nOur board deck builds itself on Monday morning. | Marcus Reed · CFO, Copperline\nSet up in an afternoon. The first dashboard went out the same day. | Emily Carter · Product Lead, Pinewick\nEvery team finally reads the same numbers. | Michael Grant · VP Product, Saltbox Studio\nThe data team gets to do real analysis again. | Lauren Price · Analytics Manager, Juniper Row\nOne place the whole company trusts for numbers. | Jordan Kim · COO, Marlow Robotics",
    benefits: ["One source of truth | Every metric defined once, used everywhere | | Shared definitions; Owners on every metric; Import from your warehouse",
      "Answers in minutes | Ask in plain words, get a chart back | | No SQL needed; Save and share; Drill into any number",
      "Alerts that matter | Know when a number moves, before the meeting | | Slack and email; Thresholds you set; Weekly digests",
      "Dashboards people read | Clean, fast and built for the job | | Templates by team; Board-ready exports; Mobile views",
      "Works with your stack | Snowflake, BigQuery, Salesforce and more | | Two-way sync; Set up in minutes; No code",
      "Access you control | Roles, row-level rules and an audit log | | SSO and roles; Approval steps; Saved views"],
    problem: ["Too many numbers, not enough answers", "Every team has its own spreadsheet and its own version of the truth. Meetings start with arguing about the numbers instead of acting on them."],
    story: { co: "Larkspur Labs", title: "How Larkspur Labs answers questions", accent: "4x faster", body: "Larkspur’s data team of four fielded 1,900 requests a year by hand. Six weeks in, every team had its own dashboards and the backlog was gone.",
      quote: "We stopped arguing about whose numbers were right.", who: "Sarah Chen · Head of Data, Larkspur Labs", stats: "2 weeks → 2 hrs | per report\n1,900 | requests a year\n62% | fewer requests\n4x | faster answers",
      before: "Numbers in a dozen spreadsheets\nTwo weeks to build one report\nA backlog nobody could clear", after: "One set of numbers every team trusts\nReports built in two hours\nThe request backlog at zero",
      cases: "Larkspur Labs | 4x | faster answers in the first quarter\nCopperline | 62% | fewer data requests\nPinewick | 12 min | to a new dashboard", start: "Four analysts, 1,900 requests a year and a shared drive full of spreadsheets. Every board meeting started with a week of pulling numbers." },
    people: "Sarah Chen | Head of Data, Larkspur Labs\nMichael Grant | VP Product, Saltbox Studio\nLauren Price | Analytics Manager, Juniper Row\nMarcus Reed | CFO, Copperline",
    compare: "One definition for every metric | ✓ | –\nAlerts when a number moves | ✓ | –\nAnswers without SQL | ✓ | –\nWorks with your warehouse | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The five metrics every team should share\nHow to build a dashboard people actually open\nWhat to automate first, and what never to",
    guide: { title: "The 2026 metrics playbook", chapters: "Benchmarks from 400 US teams | How fast teams get answers, by size | | Median and top 10%; By industry\nThe metrics that matter | Five numbers every team should share | | Definitions; Owners\nWhere reporting time goes | The three costs nobody tracks | | Manual pulls; Broken sources\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
  security: {
    key: "security",
    shot: { title: "SOC 2 readiness", kpis: "94% | Controls passing\n12 | Vendors to review\n0 | Open findings",
      rows: "Access review · Q4 | 18 apps checked | Done | ok\nLaptop encryption | 212 of 214 devices | Look | warn\nVendor review · payroll | Due Dec 9 | Look | warn\nOffboarding check | 2 accounts still active | Risk | risk\nBackup restore test | Missed in November | Risk | risk\nPolicy sign-off | 98% of staff | Done | ok",
      cal: "Access review\nAuditor walkthrough\nVendor risk call\nPolicy refresh\nSecurity standup\nTabletop exercise", sites: "New York HQ | 120 devices · all compliant | Done | ok\nChicago office | 3 laptops unencrypted | Look | warn\nRemote team | 1 MFA gap | Risk | risk\nAustin office | Audit-ready | Done | ok" },
    stats: "6 wks | To SOC 2 ready\n94% | Controls on autopilot\n0 | Audit findings\n200 hrs | Saved per audit",
    quotes: "We went from spreadsheets to SOC 2 ready in six weeks. | Lena Ortiz · Head of Compliance, Bluehaven Insurance\nOur auditors asked how we got so organized. | Mark Delaney · CISO, Ironbark Systems\nSecurity reviews used to stall deals. Now they close them. | Jennifer Walsh · VP Sales, Quarry Lane\nEvery control has an owner now. That alone was worth it. | David Morales · IT Director, Silverpine Energy\nThe first security tool our engineers don’t complain about. | Chris Taylor · CTO, Pinewick\nAudit prep went from a month to a week. | Rachel Kim · Controller, Brightwater Bank",
    benefits: ["Controls on autopilot | Checks run every day across your cloud and devices | | 300+ ready-made checks; Owners on every control; Evidence saved for you",
      "Audit-ready, always | Every piece of evidence in one place | | SOC 2, ISO 27001, HIPAA; Auditor view; One-click export",
      "Vendor reviews in days | Questionnaires sent, tracked and scored | | Risk tiers; Reminders; Review dates",
      "Access reviews made simple | See who can reach what, and fix it | | Quarterly reviews; Offboarding checks; Slack approvals",
      "Works with your stack | AWS, Google Workspace, Okta and more | | Two-way sync; Set up in minutes; No code",
      "Built for your team | Roles, approvals and views for IT and engineering | | SSO and roles; Approval steps; Saved views"],
    problem: ["Compliance shouldn’t take a quarter", "Evidence lives in screenshots and spreadsheets. Every audit means weeks of chasing, and every security questionnaire slows a deal down."],
    story: { co: "Bluehaven Insurance", title: "How Bluehaven got SOC 2 ready", accent: "in six weeks", body: "Bluehaven’s two-person IT team was collecting audit evidence by hand. Six weeks in, every control had an owner and checks ran every day.",
      quote: "We went from spreadsheets to SOC 2 ready in six weeks.", who: "Lena Ortiz · Head of Compliance, Bluehaven Insurance", stats: "4 wks → 1 wk | audit prep\n300+ | checks a day\n0 | audit findings\n200 hrs | saved per audit",
      before: "Evidence in screenshots and folders\nA month of prep before every audit\nQuestionnaires stalling deals", after: "Every control with an owner\nAudit prep done in a week\nZero findings in the 2026 audit",
      cases: "Bluehaven Insurance | 6 wks | to SOC 2 ready\nIronbark Systems | 0 | audit findings this year\nQuarry Lane | 3x | faster security reviews", start: "Two people in IT, 214 laptops and a folder of screenshots. Every audit took a month, and sales waited on every security questionnaire." },
    people: "Mark Delaney | CISO, Ironbark Systems\nLena Ortiz | Head of Compliance, Bluehaven Insurance\nChris Taylor | CTO, Pinewick\nDavid Morales | IT Director, Silverpine Energy",
    compare: "Checks that run every day | ✓ | –\nEvidence saved for you | ✓ | –\nVendor reviews tracked | ✓ | –\nAuditor view | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The ten controls auditors check first\nHow to run an access review in one afternoon\nWhat to automate first, and what never to",
    guide: { title: "The 2026 audit-ready guide", chapters: "Benchmarks from 400 US teams | How long audits take, by company size | | Median and top 10%; By industry\nThe ten controls that matter most | What auditors check first | | Access; Backups\nWhere audit time goes | The three costs nobody tracks | | Evidence chasing; Questionnaires\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
  hr: {
    key: "hr",
    shot: { title: "Open roles", kpis: "18 days | Time to hire\n42 | Interviews this week\n92% | Offer acceptance",
      rows: "Senior designer | 4 finalists | Interviewing | ok\nAccount executive · Denver | Offer sent Monday | Offer | ok\nData engineer | No interviewer for Thursday | Look | warn\nSupport lead | Feedback missing from 2 | Look | warn\nOffice manager | Posting expired | Risk | risk\nSales engineer | Candidate waiting 6 days | Risk | risk",
      cal: "Design panel\nHiring sync\nSales final round\nOnboarding · new hires\nDebrief · data role\nCulture chat", sites: "Denver office | 6 open roles · on track | Done | ok\nAtlanta office | 2 offers pending | Look | warn\nPortland office | 1 role stalled | Risk | risk\nRemote | 9 new hires this month | Done | ok" },
    stats: "50% | Faster hiring\n92% | Offer acceptance\n18 days | Time to hire\n6 hrs | Back per recruiter, each week",
    quotes: "We cut time to hire in half in one quarter. | Jennifer Walsh · VP People, Fieldstone Retail\nCandidates tell us it’s the smoothest process they’ve seen. | David Morales · Head of Talent, Tallwood Health\nSet up in an afternoon. Our first offer went out that week. | Rachel Foster · Recruiting Lead, Saltbox Studio\nEvery new hire has a plan now. That alone was worth it. | Dan Brooks · COO, Ashgrove Partners\nHiring managers actually leave feedback on time. | Emily Carter · People Partner, Cedar & Vale\nOne place for every role, every candidate, every start date. | Michael Grant · CEO, Larkspur Labs",
    benefits: ["Every role in one place | Candidates, interviews and offers on one board | | Search every pipeline; Owners on every role; Import from spreadsheets",
      "Interviews that schedule themselves | Panels booked around everyone’s calendar | | One-click scheduling; Reminders; Time zones handled",
      "Feedback on time | Scorecards that get filled in the same day | | Nudges in Slack; Shared scorecards; Fair, structured questions",
      "Offers out faster | Approvals and letters in minutes | | Offer templates; E-signature; Approval steps",
      "Works with your tools | Google, Slack, your HR system and job boards | | Two-way sync; Set up in minutes; No code",
      "Onboarding that sticks | A plan for every new hire’s first 30 days | | Checklists; Buddy assignments; Day-one setup"],
    problem: ["Great candidates don’t wait", "Interviews take a week to schedule, feedback sits in inboxes and offers need five approvals. By the time you’re ready, your favorite candidate has signed somewhere else."],
    story: { co: "Fieldstone Retail", title: "How Fieldstone cut time to hire", accent: "in half", body: "Fieldstone’s three recruiters were hiring 400 people a year from spreadsheets. One quarter in, every role had an owner and time to hire was down to 18 days.",
      quote: "We cut time to hire in half in one quarter.", who: "Jennifer Walsh · VP People, Fieldstone Retail", stats: "36 → 18 days | time to hire\n400 | hires a year\n92% | offer acceptance\n6 hrs | back per recruiter, weekly",
      before: "Candidates tracked in spreadsheets\nA week to book one interview panel\nOffers waiting on five approvals", after: "Every role with an owner and a date\nPanels booked in minutes\nOffers out the same day",
      cases: "Fieldstone Retail | 50% | faster hiring in one quarter\nTallwood Health | 92% | offer acceptance\nSaltbox Studio | 18 days | average time to hire", start: "Three recruiters, 400 hires a year and a shared spreadsheet. Candidates waited a week for each next step, and the best ones didn’t wait." },
    people: "Jennifer Walsh | VP People, Fieldstone Retail\nDavid Morales | Head of Talent, Tallwood Health\nEmily Carter | People Partner, Cedar & Vale\nDan Brooks | COO, Ashgrove Partners",
    compare: "Interviews booked for you | ✓ | –\nFeedback nudges | ✓ | –\nOffer approvals in one place | ✓ | –\nOnboarding plans | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The three numbers the best hiring teams track\nHow to book a full panel in one afternoon\nWhat to automate first, and what never to",
    guide: { title: "The 2026 hiring playbook", chapters: "Benchmarks from 400 US teams | Time to hire, by role and company size | | Median and top 10%; By industry\nThe 12 habits of fast hiring teams | What they do every week | | Owners on every role; Feedback in 24 hours\nWhere candidates drop off | The three delays nobody tracks | | Scheduling; Approvals\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
  finance: {
    key: "finance",
    shot: { title: "December close", kpis: "3 days | To close\n$4.8M | Spend this quarter\n99% | Invoices matched",
      rows: "Bank reconciliation | All accounts matched | Done | ok\nAccruals · December | Waiting on 2 teams | Look | warn\nVendor invoices | 14 to approve | Look | warn\nRevenue schedule | Variance over 5% | Risk | risk\nCard receipts | 9 missing | Risk | risk\nPayroll journal | Posted Monday | Done | ok",
      cal: "Close kickoff\nFlux review\nAudit prep\nBudget sync\nBoard pack review\nTeam standup", sites: "Chicago HQ | 214 vendors · all paid | Done | ok\nDallas office | 3 invoices on hold | Look | warn\nPhoenix office | 1 card over limit | Risk | risk\nAtlanta office | Closed for December | Done | ok" },
    stats: "3 days | To close the books\n$2.4M | Saved last year\n99% | Invoices auto-matched\n9 hrs | Back each week",
    quotes: "We close in three days now, not ten. | Marcus Reed · CFO, Cedar & Vale\nThe first tool our finance and ops teams both like. | Rachel Kim · Controller, Brightwater Bank\nSet up in an afternoon. Paid for itself in the first quarter. | Lauren Price · Head of FP&A, Copperline\nEvery invoice has an owner now. That alone was worth it. | Mark Delaney · VP Finance, Kestrel Freight\nOur auditors asked how we got so organized. | Lena Ortiz · Controller, Juniper Row\nFinally one set of numbers the whole company trusts. | Jordan Kim · COO, Quarry Lane",
    benefits: ["Close in days, not weeks | Every task, owner and deadline on one checklist | | Recurring close tasks; Owners on every step; Import from spreadsheets",
      "Invoices that match themselves | Purchase orders, receipts and bills, matched for you | | 99% auto-matched; Exceptions flagged; Approval steps",
      "See what you spend | By team, vendor and quarter, without a spreadsheet | | Live totals by vendor; Budget alerts; Export for the board",
      "Audit-ready | A full trail for every change, ready when auditors ask | | Every edit logged; Who approved what; One-click export",
      "Works with your tools | NetSuite, QuickBooks, your bank and your cards | | Two-way sync; Set up in minutes; No code",
      "Built for your team | Roles, approvals and views that match how you work | | SSO and roles; Approval steps; Saved views"],
    problem: ["Month-end shouldn’t take half the month", "Numbers live in spreadsheets, receipts live in inboxes, and every close means late nights chasing the same people for the same answers."],
    story: { co: "Cedar & Vale", title: "How Cedar & Vale closes the books", accent: "in three days", body: "Cedar & Vale’s finance team of five took ten days to close every month. One quarter in, every task had an owner and the close took three.",
      quote: "We close in three days now, not ten.", who: "Marcus Reed · CFO, Cedar & Vale", stats: "10 → 3 days | to close\n4,200 | invoices a month\n$310K | saved in year one\n99% | auto-matched",
      before: "The close tracked in a spreadsheet\nTen days to close each month\nReceipts chased by email", after: "Every task with an owner and a date\nThe books closed in three days\nReceipts matched on their own",
      cases: "Cedar & Vale | 3 days | to close the books\nBrightwater Bank | $310K | saved in year one\nCopperline | 99% | invoices auto-matched", start: "Five people, 4,200 invoices a month and a close checklist in a spreadsheet. Every month-end ran past day ten." },
    people: "Marcus Reed | CFO, Cedar & Vale\nRachel Kim | Controller, Brightwater Bank\nLauren Price | Head of FP&A, Copperline\nMark Delaney | VP Finance, Kestrel Freight",
    compare: "A close checklist with owners | ✓ | –\nInvoices matched for you | ✓ | –\nWho changed what | ✓ | –\nWorks with NetSuite and QuickBooks | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The three numbers the best finance teams check every Monday\nHow to cut your close by a week\nWhat to automate first, and what never to",
    guide: { title: "The 2026 close playbook", chapters: "Benchmarks from 400 US teams | How long the close takes, by company size | | Median and top 10%; By industry\nThe 12 habits of the fastest closers | What they do every month | | Owners on every task; Daily matching\nWhere time and money leak | The three costs nobody tracks | | Manual matching; Late receipts\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
  devtools: {
    key: "devtools",
    shot: { title: "Release board", kpis: "38 | Deploys this week\n99.98% | Uptime\n11 min | Median build",
      rows: "Checkout service v2.14 | Ready to ship · 3 pm | Review | warn\nSearch index rebuild | Tests passing | Review | warn\nPayments API | Error rate up 2% | Risk | risk\nMobile app 6.2 | Waiting on store review | Risk | risk\nAuth service v5.1 | Shipped Monday | Done | ok\nDocs site | Shipped today | Done | ok",
      cal: "Release planning\nIncident review\nArchitecture sync\nOn-call handoff\nSprint demo\nTeam standup", sites: "us-east-1 | 214 services · healthy | Live | ok\nus-west-2 | 3 slow endpoints | Look | warn\neu-west-1 | 1 failing check | Risk | risk\nap-south-1 | Healthy | Live | ok" },
    stats: "3x | More deploys a week\n60% | Fewer incidents\n11 min | Median build\n9 hrs | Back per engineer, monthly",
    quotes: "We ship three times a week now, without the late nights. | Chris Taylor · CTO, Pinewick\nOn-call finally feels calm. | Michael Grant · VP Engineering, Marlow Robotics\nSet up in an afternoon. The first fix shipped that day. | Rachel Kim · Staff Engineer, Larkspur Labs\nEvery alert has an owner now. That alone was worth it. | David Morales · Head of Platform, Ironbark Systems\nThe first dev tool our whole team actually likes. | Emily Carter · Engineering Manager, Saltbox Studio\nOne place for every release, every service, every incident. | Jordan Kim · COO, Quarry Lane",
    benefits: ["Every release in one place | Builds, deploys and rollbacks on one board | | Search every service; Owners on every release; Import from your repos",
      "Catch issues before customers do | Alerts reach the right engineer in seconds | | Smart routing; Slack and phone; Escalates if no one acts",
      "Faster builds | Cached, parallel and predictable | | 11-minute median; Flaky test detection; Cost per build",
      "A trail for every change | Who shipped what, when and why | | Every deploy logged; Linked to tickets; One-click rollback",
      "Works with your stack | GitHub, GitLab, AWS, Kubernetes and more | | Two-way sync; Set up in minutes; Terraform provider",
      "Built for your team | Roles, approvals and views for every squad | | SSO and roles; Approval steps; Saved views"],
    problem: ["Shipping shouldn’t feel risky", "Releases wait on manual checks, alerts wake up the wrong person, and nobody is sure what changed. Every incident costs a day of digging."],
    story: { co: "Pinewick", title: "How Pinewick ships three times", accent: "as often", body: "Pinewick’s 40 engineers shipped once a week and dreaded on-call. One quarter in, they deployed daily and incidents were down 60%.",
      quote: "We ship three times a week now, without the late nights.", who: "Chris Taylor · CTO, Pinewick", stats: "1 → 3 | deploys a week, per team\n40 | engineers\n60% | fewer incidents\n11 min | median build",
      before: "Releases on a shared calendar\nA day of checks before every deploy\nAlerts paging the whole team", after: "Every release with an owner\nDeploys in 11 minutes\nAlerts routed to the right person",
      cases: "Pinewick | 3x | more deploys a week\nMarlow Robotics | 60% | fewer incidents\nLarkspur Labs | 11 min | median build", start: "Forty engineers, one release a week and an on-call rotation nobody wanted. Every incident started with asking what changed." },
    people: "Chris Taylor | CTO, Pinewick\nMichael Grant | VP Engineering, Marlow Robotics\nRachel Kim | Staff Engineer, Larkspur Labs\nDavid Morales | Head of Platform, Ironbark Systems",
    compare: "Every deploy logged | ✓ | –\nAlerts to the right engineer | ✓ | –\nOne-click rollback | ✓ | –\nWorks with GitHub and GitLab | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The four numbers the best engineering teams track\nHow to make on-call calm in one sprint\nWhat to automate first, and what never to",
    guide: { title: "The 2026 shipping playbook", chapters: "Benchmarks from 400 US teams | How often teams ship, by size | | Median and top 10%; By stack\nThe 12 habits of fast teams | What they do every sprint | | Small releases; Owners on every alert\nWhere engineering time goes | The three costs nobody tracks | | Flaky tests; Slow reviews\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
  logistics: {
    key: "logistics",
    shot: { title: "Shipments today", kpis: "1,284 | Shipments today\n98% | On time\n14 | Docks open",
      rows: "Chicago → Dallas · #4471 | Arrives 2:40 pm | On time | ok\nAtlanta → Miami · #4480 | Driver checked in | On time | ok\nColumbus DC · dock 6 | Trailer 40 min late | Late | risk\nDenver → Salt Lake · #4492 | Weather on I-80 | Look | warn\nReno DC · pick list 88 | Short 12 cases | Look | warn\nMemphis → Nashville · #4501 | Delivered 9:12 am | Done | ok",
      cal: "Carrier review\nDock planning\nPeak season sync\nDriver safety call\nInventory count\nOps standup", sites: "Chicago DC | 214 loads · all on time | On time | ok\nDallas DC | 3 trucks waiting | Look | warn\nColumbus DC | 1 late trailer | Late | risk\nAtlanta DC | Ready for peak | Done | ok" },
    stats: "98% | On-time delivery\n32% | Less time at the dock\n$1.1M | Saved on freight\n14 | Sites on one screen",
    quotes: "We know where every truck is before the customer asks. | Mark Delaney · VP Operations, Kestrel Freight\nLate shipments dropped by two thirds in one quarter. | Jordan Kim · COO, Orchard Hill Foods\nSet up in an afternoon. Live at every site by Friday. | Lauren Price · Logistics Manager, Fieldstone Retail\nEvery delay has an owner now. That alone was worth it. | Dan Brooks · Director of Fulfillment, Copperline\nThe first tool our drivers and dispatchers both like. | David Morales · Fleet Manager, Silverpine Energy\nOne screen for every site, every dock, every load. | Sarah Chen · Head of Supply Chain, Tallwood Health",
    benefits: ["Every shipment on one screen | Loads, docks and drivers across every site | | Live map; Owners on every load; Import from your TMS",
      "Know about delays first | Alerts before the customer calls | | ETA changes; Weather and traffic; Escalates if no one acts",
      "Less time at the dock | Appointments that match your crews | | Dock scheduling; Yard view; Carrier check-in",
      "Proof for every delivery | Photos, signatures and times, saved for you | | Every stop logged; Claims-ready; One-click export",
      "Works with your tools | Your TMS, WMS, ELDs and carriers | | Two-way sync; Set up in minutes; No code",
      "Built for the floor | Simple views for dispatch, docks and drivers | | Phone and tablet; Roles; Saved views"],
    problem: ["Late loads cost more than freight", "Dispatch runs on phone calls and spreadsheets. By the time you hear about a delay, your customer already has, and the fees are already on the invoice."],
    story: { co: "Kestrel Freight", title: "How Kestrel Freight cut late shipments", accent: "by two thirds", body: "Kestrel’s dispatch team of six tracked 1,200 loads a day across 14 sites by phone. One quarter in, every load had an owner and late shipments were down 68%.",
      quote: "We know where every truck is before the customer asks.", who: "Mark Delaney · VP Operations, Kestrel Freight", stats: "68% | fewer late loads\n1,200 | loads a day\n$1.1M | saved on freight\n32% | less dock time",
      before: "Loads tracked by phone and spreadsheet\nDelays found when customers called\nTrucks waiting hours at the dock", after: "Every load with an owner and an ETA\nDelays flagged an hour ahead\nDock time down by a third",
      cases: "Kestrel Freight | 68% | fewer late shipments\nOrchard Hill Foods | $1.1M | saved on freight\nCopperline | 32% | less time at the dock", start: "Six dispatchers, 1,200 loads a day, 14 sites and a lot of phone calls. Customers found out about delays before the team did." },
    people: "Mark Delaney | VP Operations, Kestrel Freight\nSarah Chen | Head of Supply Chain, Tallwood Health\nDan Brooks | Director of Fulfillment, Copperline\nLauren Price | Logistics Manager, Fieldstone Retail",
    compare: "Every load on one map | ✓ | –\nAlerts before delays | ✓ | –\nDock scheduling | ✓ | –\nProof of delivery saved | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The three numbers the best operations teams track\nHow to cut dock time by a third\nWhat to automate first, and what never to",
    guide: { title: "The 2026 on-time playbook", chapters: "Benchmarks from 400 US shippers | On-time rates, by lane and size | | Median and top 10%; By industry\nThe 12 habits of on-time teams | What they do every shift | | Owners on every load; Alerts an hour ahead\nWhere time and money leak | The three costs nobody tracks | | Dock wait; Detention fees\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
  marketing: {
    key: "marketing",
    shot: { title: "Pipeline this quarter", kpis: "$3.2M | Pipeline sourced\n4.1x | Return on spend\n1,240 | Qualified leads",
      rows: "Spring webinar series | 412 sign-ups | Live | ok\nRetargeting · LinkedIn | Cost per lead up 18% | Look | warn\nPartner newsletter | Sends Thursday | Look | warn\nPricing page test | Losing to control | Risk | risk\nTrade show follow-up | 90 leads not contacted | Risk | risk\nCustomer story launch | 3,100 views | Done | ok",
      cal: "Campaign kickoff\nContent review\nWebinar dry run\nBudget check-in\nLaunch day\nTeam standup", sites: "New York | 3 events · on track | Done | ok\nChicago | Venue to confirm | Look | warn\nSan Francisco | Speaker dropped | Risk | risk\nAustin | Sold out | Done | ok" },
    stats: "4.1x | Return on ad spend\n38% | More pipeline\n$3.2M | Pipeline last quarter\n9 hrs | Back each week",
    quotes: "We finally know which campaigns bring in pipeline. | Emily Carter · VP Marketing, Juniper Row\nOur board stopped asking what marketing does. | Jennifer Walsh · CMO, Brightwater Bank\nSet up in an afternoon. The first report went to sales that day. | Rachel Foster · Demand Gen Lead, Saltbox Studio\nEvery lead has an owner now. That alone was worth it. | Michael Grant · VP Sales, Larkspur Labs\nThe first tool our marketing and sales teams both like. | Lauren Price · Marketing Ops, Copperline\nOne place for every campaign, every lead, every dollar. | Jordan Kim · CEO, Pinewick",
    benefits: ["Every campaign in one place | Plans, budgets and results on one calendar | | Search every channel; Owners on every campaign; Import from spreadsheets",
      "See what drives pipeline | Every dollar tied to deals, not clicks | | Multi-touch reports; By channel and region; Board-ready exports",
      "Leads that never go cold | The right rep gets every lead in minutes | | Smart routing; Slack alerts; Escalates if no one acts",
      "Spend where it works | Budgets that move with results | | Live spend by channel; Budget alerts; Forecasts",
      "Works with your tools | Salesforce, HubSpot, LinkedIn, Google and more | | Two-way sync; Set up in minutes; No code",
      "Built for your team | Roles, approvals and views for every channel | | SSO and roles; Approval steps; Saved views"],
    problem: ["Half the budget, and nobody knows which half", "Campaign data lives in six tools and a spreadsheet. Leads sit for days before anyone calls, and every board meeting starts with a debate about attribution."],
    story: { co: "Juniper Row", title: "How Juniper Row grew pipeline", accent: "by 38%", body: "Juniper Row’s marketing team of five ran 60 campaigns a quarter from spreadsheets. One quarter in, every lead had an owner and pipeline was up 38%.",
      quote: "We finally know which campaigns bring in pipeline.", who: "Emily Carter · VP Marketing, Juniper Row", stats: "38% | more pipeline\n60 | campaigns a quarter\n4.1x | return on spend\n9 hrs | back each week",
      before: "Campaigns tracked in spreadsheets\nLeads waiting days for a call\nNo clear line from spend to deals", after: "Every campaign with an owner and a budget\nLeads called within an hour\nPipeline tied to every dollar",
      cases: "Juniper Row | 38% | more pipeline in one quarter\nBrightwater Bank | 4.1x | return on ad spend\nSaltbox Studio | 1 hr | from lead to first call", start: "Five marketers, 60 campaigns a quarter and six tools that didn’t talk to each other. Leads waited days before anyone called." },
    people: "Emily Carter | VP Marketing, Juniper Row\nJennifer Walsh | CMO, Brightwater Bank\nRachel Foster | Demand Gen Lead, Saltbox Studio\nMichael Grant | VP Sales, Larkspur Labs",
    compare: "Spend tied to pipeline | ✓ | –\nLeads routed in minutes | ✓ | –\nOne campaign calendar | ✓ | –\nWorks with Salesforce and HubSpot | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The three numbers the best marketing teams report\nHow to tie every campaign to pipeline in one afternoon\nWhat to automate first, and what never to",
    guide: { title: "The 2026 pipeline playbook", chapters: "Benchmarks from 400 US teams | Where pipeline comes from, by deal size | | Median and top 10%; By channel\nThe 12 habits of top teams | What they do every week | | Owners on every lead; Weekly reviews\nWhere budget leaks | The three costs nobody tracks | | Slow follow-up; Wasted spend\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
  support: {
    key: "support",
    shot: { title: "Support queue", kpis: "4 min | First reply\n96% | Customer satisfaction\n312 | Tickets solved today",
      rows: "Login issue · Ashgrove | Replied in 3 min | Solved | ok\nBilling question · Pinewick | Waiting on finance | Look | warn\nBug report · Copperline | Sent to engineering | Look | warn\nOutage report · Quarry Lane | 14 customers affected | Risk | risk\nRefund request · Saltbox | Past the 24-hour goal | Risk | risk\nFeature request · Larkspur | Logged for product | Done | ok",
      cal: "Queue review\nEscalations sync\nNew agent training\nProduct handoff\nCSAT readout\nTeam standup", sites: "Phoenix team | 96% CSAT · on track | Done | ok\nTampa team | Queue over 2 hours | Look | warn\nRemote team | 1 escalation open | Risk | risk\nBoise team | All caught up | Done | ok" },
    stats: "4 min | First reply\n96% | Customer satisfaction\n40% | Fewer tickets\n9 hrs | Back per agent, each week",
    quotes: "We answer customers in minutes, not days. | Sarah Chen · VP Support, Ashgrove Partners\nOur CSAT went from 81% to 96% in one quarter. | Rachel Foster · Head of Support, Tallwood Health\nSet up in an afternoon. The whole team was live by Friday. | Chris Taylor · Support Ops, Quarry Lane\nEvery ticket has an owner now. That alone was worth it. | Dan Brooks · COO, Copperline\nThe first help desk our agents actually like. | Emily Carter · Support Lead, Pinewick\nOne inbox for email, chat and phone. | Jordan Kim · Head of Customer Success, Saltbox Studio",
    benefits: ["One inbox for everything | Email, chat and phone in one queue | | Search every ticket; Owners on every ticket; Import from your old help desk",
      "Never miss a reply goal | Alerts before a ticket goes late | | Reply goals by plan; Slack and email; Escalates if no one acts",
      "Answers that write themselves | Saved replies and a help center customers use | | Suggested answers; Help center; 40% fewer tickets",
      "See how you’re doing | CSAT, reply times and volume by team | | Live reports; Weekly digests; Export for leadership",
      "Works with your tools | Salesforce, HubSpot, Slack, Jira and more | | Two-way sync; Set up in minutes; No code",
      "Built for your team | Roles, queues and views for every shift | | SSO and roles; Approval steps; Saved views"],
    problem: ["Customers notice every slow reply", "Tickets live in three inboxes, nobody knows who owns what, and the same questions come in every day. Every slow answer costs you a customer."],
    story: { co: "Ashgrove Partners", title: "How Ashgrove cut first reply time", accent: "to four minutes", body: "Ashgrove’s eight agents answered 9,000 tickets a month across three inboxes. One quarter in, every ticket had an owner and first replies took four minutes.",
      quote: "We answer customers in minutes, not days.", who: "Sarah Chen · VP Support, Ashgrove Partners", stats: "2 days → 4 min | first reply\n9,000 | tickets a month\n96% | customer satisfaction\n40% | fewer tickets",
      before: "Tickets spread across three inboxes\nTwo days to a first reply\nThe same questions every day", after: "Every ticket with an owner\nFirst replies in four minutes\n40% of questions answered by the help center",
      cases: "Ashgrove Partners | 4 min | first reply time\nTallwood Health | 96% | customer satisfaction\nQuarry Lane | 40% | fewer tickets", start: "Eight agents, 9,000 tickets a month and three inboxes. Customers waited two days for a first reply." },
    people: "Sarah Chen | VP Support, Ashgrove Partners\nRachel Foster | Head of Support, Tallwood Health\nJordan Kim | Head of Customer Success, Saltbox Studio\nChris Taylor | Support Ops, Quarry Lane",
    compare: "One inbox for every channel | ✓ | –\nAlerts before a reply goes late | ✓ | –\nSaved replies and help center | ✓ | –\nWorks with Salesforce and Jira | ✓ | –\nSet up in a day | ✓ | ✓",
    learn: "The three numbers the best support teams track\nHow to cut first reply time in one afternoon\nWhat to automate first, and what never to",
    guide: { title: "The 2026 support playbook", chapters: "Benchmarks from 400 US teams | Reply times, by team size | | Median and top 10%; By industry\nThe 12 habits of the best teams | What they do every shift | | Owners on every ticket; Reply goals\nWhere time goes | The three costs nobody tracks | | Repeat questions; Handoffs\nA 30-day plan | Week-by-week steps you can copy | | Checklists; Templates" },
  },
};
/** A report picture's "where the time goes" bars, per topic. */
export const TIME_ROWS: Record<string, string> = {
  analytics: "Pulling numbers by hand | 9 hrs a week | Fix | warn\nFixing broken sources | 5 hrs a week | Fix | warn\nRebuilding old reports | 3 hrs a week | Fix | warn",
  security: "Collecting evidence | 9 hrs a week | Fix | warn\nAnswering questionnaires | 5 hrs a week | Fix | warn\nManual access reviews | 3 hrs a week | Fix | warn",
  hr: "Scheduling interviews | 9 hrs a week | Fix | warn\nChasing feedback | 5 hrs a week | Fix | warn\nOffer approvals | 3 hrs a week | Fix | warn",
  finance: "Matching invoices | 9 hrs a week | Fix | warn\nChasing receipts | 5 hrs a week | Fix | warn\nReconciling by hand | 3 hrs a week | Fix | warn",
  devtools: "Waiting on builds | 9 hrs a week | Fix | warn\nTriaging alerts | 5 hrs a week | Fix | warn\nManual release checks | 3 hrs a week | Fix | warn",
  logistics: "Calling for ETAs | 9 hrs a week | Fix | warn\nRescheduling docks | 5 hrs a week | Fix | warn\nFiling delivery proof | 3 hrs a week | Fix | warn",
  marketing: "Building reports | 9 hrs a week | Fix | warn\nCleaning lead lists | 5 hrs a week | Fix | warn\nChasing budget approvals | 3 hrs a week | Fix | warn",
  support: "Answering repeat questions | 9 hrs a week | Fix | warn\nHanding off tickets | 5 hrs a week | Fix | warn\nBuilding weekly reports | 3 hrs a week | Fix | warn",
};
export const topicOf = (k: string | undefined): Topic => TOPICS[k ?? ""] ?? TOPICS.analytics!;
/** The hero's product picture words for a topic, with the fields each picture kind draws (lib/lp-looks.ts). */
export function shotFor(t: Topic, mock: string, title?: string): Record<string, string> {
  const rows = (n: number, src = t.shot.rows) => src.split("\n").slice(0, n).join("\n");
  const T = title ?? t.shot.title;
  switch (mock) {
    case "dashboard": return { mock, shot_title: T, kpis: t.shot.kpis, rows: rows(3) };
    case "analytics": return { mock, shot_title: T, kpis: t.shot.kpis };
    case "pipeline": return { mock, shot_title: T, rows: rows(6) };
    case "report": return { mock, shot_title: T, kpis: t.shot.kpis, rows: TIME_ROWS[t.key] ?? rows(3) };
    case "table": return { mock, shot_title: T, rows: rows(5) };
    case "chat": return { mock, shot_title: T, rows: rows(3) };
    case "mobile": return { mock, shot_title: T, kpis: t.shot.kpis, rows: rows(3) };
    case "map": return { mock, shot_title: T, kpis: t.shot.kpis, rows: t.shot.sites };
    case "calendar": return { mock, shot_title: T, rows: t.shot.cal.split("\n").map((x) => `${x} | | | `).join("\n") };
    default: return { mock, shot_title: T };
  }
}
/** Eight made-up logos for a topic (a different run of FIRMS per topic). */
export const firmsFor = (t: Topic) => { const i = Object.keys(TOPICS).indexOf(t.key) * 2; return [...FIRMS.slice(i), ...FIRMS.slice(0, i)].slice(0, 8); };
