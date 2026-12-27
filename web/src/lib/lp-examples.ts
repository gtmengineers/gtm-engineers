// Real B2B pages as templates: screenshots of the top of each page (1440 px wide, shown at 720), each linking to the
// live page. "Use this template" builds the page's structure (its sections, in order) in the customer's brand and
// words, never a copy; if the page can't be read, the type's own layout (`base`, a key of TEMPLATES in lib/lp.ts)
// is used.
export type Example = { id: string; type: string; company: string; target?: string; url: string; title: string; img: string };
export const TYPES: { key: string; label: string; base: string; hint: string }[] = [
 {
  "key": "one",
  "label": "1:1 account page",
  "base": "one",
  "hint": "Made for one named company"
 },
 {
  "key": "demo",
  "label": "Demo request",
  "base": "demo",
  "hint": "Book a demo"
 },
 {
  "key": "campaign",
  "label": "Campaign page",
  "base": "demo",
  "hint": "One ad's offer, one button"
 },
 {
  "key": "trial",
  "label": "Free trial",
  "base": "try",
  "hint": "Start free"
 },
 {
  "key": "story",
  "label": "Customer story",
  "base": "story",
  "hint": "How a customer did it"
 },
 {
  "key": "webinar",
  "label": "Webinar or event",
  "base": "webinar",
  "hint": "Save a seat"
 },
 {
  "key": "report",
  "label": "Report download",
  "base": "report",
  "hint": "Get the report"
 },
 {
  "key": "roi",
  "label": "Business case (ROI)",
  "base": "roi",
  "hint": "What they'd save"
 },
 {
  "key": "switch",
  "label": "Switch from a competitor",
  "base": "switch",
  "hint": "Why teams switch"
 },
 {
  "key": "try",
  "label": "Try it now",
  "base": "try",
  "hint": "Click through the product"
 }
];
export const EXAMPLES: Example[] = [
 {
  "id": "ironclad-campaign",
  "type": "campaign",
  "company": "Ironclad",
  "url": "https://go.ironcladapp.com/BNH1kZAhA",
  "title": "Ironclad",
  "img": "/lp-examples/ads/campaign/ironclad-campaign.jpg"
 },
 {
  "id": "snowflake-campaign",
  "type": "campaign",
  "company": "Snowflake",
  "url": "https://www.snowflake.com/en/abm/emea/bnl/modernize-data-platform",
  "title": "Modernize Your Data Platform",
  "img": "/lp-examples/ads/campaign/snowflake-campaign.jpg"
 },
 {
  "id": "vanta-campaign",
  "type": "campaign",
  "company": "Vanta",
  "url": "https://www.vanta.com/landing/soc-2-compliance-software",
  "title": "Your trusted SOC 2 compliance software",
  "img": "/lp-examples/ads/campaign/vanta-campaign.jpg"
 },
 {
  "id": "loopio-campaign",
  "type": "campaign",
  "company": "Loopio",
  "url": "https://loopio.com/ai-proposal-management-software",
  "title": "Request a Demo | Loopio Proposal Software",
  "img": "/lp-examples/ads/campaign/loopio-campaign.jpg"
 },
 {
  "id": "wiz-campaign",
  "type": "campaign",
  "company": "Wiz",
  "url": "https://www.wiz.io/lp/nb-iac-b",
  "title": "Security built for Dev and DevOps teams | Wiz&lt; | Wiz",
  "img": "/lp-examples/ads/campaign/wiz-campaign.jpg"
 },
 {
  "id": "qualified-campaign",
  "type": "campaign",
  "company": "Qualified",
  "url": "https://www.qualified.com/welcome/ai-pipeline-generation-platform",
  "title": "AI Pipeline Generation Platform",
  "img": "/lp-examples/ads/campaign/qualified-campaign.jpg"
 },
 {
  "id": "mixpanel-campaign",
  "type": "campaign",
  "company": "Mixpanel",
  "url": "https://mixpanel.com/m/lp-product/product-analytics",
  "title": "Product Analytics Software | Mixpanel",
  "img": "/lp-examples/ads/campaign/mixpanel-campaign.jpg"
 },
 {
  "id": "spotdraft-campaign",
  "type": "campaign",
  "company": "SpotDraft",
  "url": "https://www.spotdraft.com/ai-contract-drafting",
  "title": "AI Contract Lifecycle Management Software | SpotDraft",
  "img": "/lp-examples/ads/campaign/spotdraft-campaign.jpg"
 },
 {
  "id": "deel-campaign",
  "type": "campaign",
  "company": "Deel",
  "url": "https://www.deel.com/plp/contractors",
  "title": "Hire Independent Contractors Globally - Contractor Employment Contract | Deel Co",
  "img": "/lp-examples/ads/campaign/deel-campaign.jpg"
 },
 {
  "id": "conga-campaign",
  "type": "campaign",
  "company": "Conga",
  "url": "https://conga.com/pom-sales",
  "title": "See POM in Action | Price Optimization with AI",
  "img": "/lp-examples/ads/campaign/conga-campaign.jpg"
 },
 {
  "id": "rippling-campaign",
  "type": "campaign",
  "company": "Rippling",
  "url": "https://www.rippling.com/lp/paid-peo",
  "title": "#1 PEO Software for Tech &amp; Modern Businesses | Rippling",
  "img": "/lp-examples/ads/campaign/rippling-campaign.jpg"
 },
 {
  "id": "zendesk-campaign",
  "type": "campaign",
  "company": "Zendesk",
  "url": "https://www.zendesk.com/lp/brand",
  "title": "Best-in-class customer service for all",
  "img": "/lp-examples/ads/campaign/zendesk-campaign.jpg"
 },
 {
  "id": "bill-campaign",
  "type": "campaign",
  "company": "BILL",
  "url": "https://www.bill.com/lp/corporate-cards",
  "title": "Corporate Cards with Fast and Flexible Business Credit | BILL",
  "img": "/lp-examples/ads/campaign/bill-campaign.jpg"
 },
 {
  "id": "drata-campaign",
  "type": "campaign",
  "company": "Drata",
  "url": "https://try.drata.com/product/soc-2",
  "title": "SOC 2 Compliance Automation Software | Drata",
  "img": "/lp-examples/ads/campaign/drata-campaign.jpg"
 },
 {
  "id": "datadog-campaign",
  "type": "campaign",
  "company": "Datadog",
  "url": "https://www.datadoghq.com/dg/security/kubernetes-security-monitoring",
  "title": "Kubernetes Security Monitoring | Datadog",
  "img": "/lp-examples/ads/campaign/datadog-campaign.jpg"
 },
 {
  "id": "salesloft-campaign",
  "type": "campaign",
  "company": "Salesloft",
  "url": "https://engage.salesloft.com/AzIf0Kjhy",
  "title": "Salesloft x SwissLog",
  "img": "/lp-examples/ads/campaign/salesloft-campaign.jpg"
 },
 {
  "id": "monday-com-campaign",
  "type": "campaign",
  "company": "monday.com",
  "url": "https://monday.com/ap/crm/smb",
  "title": "monday CRM for Small Business | Manage Clients &amp; Deals",
  "img": "/lp-examples/ads/campaign/monday-com-campaign.jpg"
 },
 {
  "id": "paylocity-campaign",
  "type": "campaign",
  "company": "Paylocity",
  "url": "https://www.paylocity.com/our-products",
  "title": "HR & Payroll - Paylocity® - Powerful HR & Payroll Tools",
  "img": "/lp-examples/ads/campaign/paylocity-campaign.jpg"
 },
 {
  "id": "miro-campaign",
  "type": "campaign",
  "company": "Miro",
  "url": "https://miro.com/aq/paid-search/gantt-chart-generator",
  "title": "Miro&#x27;s gantt chart generator",
  "img": "/lp-examples/ads/campaign/miro-campaign.jpg"
 },
 {
  "id": "notion-campaign",
  "type": "campaign",
  "company": "Notion",
  "url": "https://www.notion.com/lp/mobileai",
  "title": "Meet your AI team | Notion",
  "img": "/lp-examples/ads/campaign/notion-campaign.jpg"
 },
 {
  "id": "clari-campaign",
  "type": "campaign",
  "company": "Clari",
  "url": "https://www.clarityq.ai/game-analytics",
  "title": "Game Analytics with AI | ClarityQ",
  "img": "/lp-examples/ads/campaign/clari-campaign.jpg"
 },
 {
  "id": "servicetitan-campaign",
  "type": "campaign",
  "company": "ServiceTitan",
  "url": "https://www.servicetitan.com/go/brand",
  "title": "ServiceTitan | The #1 Field Service Software &amp; CRM",
  "img": "/lp-examples/ads/campaign/servicetitan-campaign.jpg"
 },
 {
  "id": "semrush-campaign",
  "type": "campaign",
  "company": "Semrush",
  "url": "https://ad.doubleclick.net/ddm/trackclk/N463808.271051LINKEDIN/B37075379.459854991;dc_trk_aid=653903078;dc_trk_cid=267552141;dc_lat=;dc_rdid=;tag_for_child_directed_treatment=;tfua=;gdpr=$%7BGDPR%7D;gdpr_consent=$%7BGDPR_CONSENT_755%7D;ltd=;dc_tdv=1",
  "title": "Grow your brand’s visibility in AI search",
  "img": "/lp-examples/ads/campaign/semrush-campaign.jpg"
 },
 {
  "id": "tipalti-campaign",
  "type": "campaign",
  "company": "Tipalti",
  "url": "https://tipalti.com/accounts-payable-ptr-2",
  "title": "AP Automation Software | Tipalti",
  "img": "/lp-examples/ads/campaign/tipalti-campaign.jpg"
 },
 {
  "id": "gorgias-campaign",
  "type": "campaign",
  "company": "Gorgias",
  "url": "https://chromewebstore.google.com/search/Gaia%20for%20Zendesk%20%E2%80%94%20AI%20Agent%20Optimizer%20%26%20Customer%20Insights",
  "title": "Chrome Web Store - Search Results",
  "img": "/lp-examples/ads/campaign/gorgias-campaign.jpg"
 },
 {
  "id": "brex-campaign",
  "type": "campaign",
  "company": "Brex",
  "url": "https://www.brex.com/lp/product/credit-card",
  "title": "Corporate credit cards for startups and growing businesses",
  "img": "/lp-examples/ads/campaign/brex-campaign.jpg"
 },
 {
  "id": "freshworks-campaign",
  "type": "campaign",
  "company": "Freshworks",
  "url": "https://www.freshworks.com/freshdesk/lp/home",
  "title": "AI Customer Service Software | Freshdesk",
  "img": "/lp-examples/ads/campaign/freshworks-campaign.jpg"
 },
 {
  "id": "salesforce-switch",
  "type": "campaign",
  "company": "Salesforce",
  "url": "https://salesforce.com/small-business",
  "title": "Salesforce for Small Business",
  "img": "/lp-examples/exa/switch/salesforce-switch.jpg"
 },
 {
  "id": "plooto-campaign",
  "type": "campaign",
  "company": "Plooto",
  "url": "https://www.plooto.com/lp/accounting-first",
  "title": "Plooto - Business Invoice Management",
  "img": "/lp-examples/exa/campaign/plooto-campaign.jpg"
 },
 {
  "id": "dynameet-campaign",
  "type": "campaign",
  "company": "Dynameet",
  "url": "https://dynameet.ai/en",
  "title": "Meeton ai｜The AI SDR Platform that turns your Website into meetings",
  "img": "/lp-examples/exa/campaign/dynameet-campaign.jpg"
 },
 {
  "id": "sage-campaign",
  "type": "campaign",
  "company": "Sage",
  "url": "https://www.sage.com/en-us/sage-business-cloud/intacct",
  "title": "Sage Intacct: AI-Powered Accounting & Financial Management Software | Sage US",
  "img": "/lp-examples/exa/campaign/sage-campaign.jpg"
 },
 {
  "id": "6sense-campaign",
  "type": "story",
  "company": "6sense",
  "url": "https://6sense.com/customer-stories/sap-x-6sense-embedding-intelligence-in-the-data-foundation",
  "title": "Just a moment...",
  "img": "/lp-examples/ads/campaign/6sense-campaign.jpg"
 },
 {
  "id": "1mind-story",
  "type": "story",
  "company": "1Mind",
  "url": "https://www.1mind.com/case-study/experity",
  "title": "Case Study | Experity",
  "img": "/lp-examples/exa/story/1mind-story.jpg"
 },
 {
  "id": "exa-story",
  "type": "story",
  "company": "Exa",
  "url": "https://exa.ai/library/organization/53113l6h6tw",
  "title": "ProofBridge",
  "img": "/lp-examples/exa/story/exa-story.jpg"
 },
 {
  "id": "mollie-story",
  "type": "story",
  "company": "Mollie",
  "url": "https://www.mollie.com/success-stories/powersheds",
  "title": "How Powersheds unlocked express checkout and 88% web revenue growth",
  "img": "/lp-examples/exa/story/mollie-story.jpg"
 },
 {
  "id": "punchb2b-story",
  "type": "story",
  "company": "Punchb2b",
  "url": "https://www.punchb2b.com/case-studies",
  "title": "Case Studies",
  "img": "/lp-examples/exa/story/punchb2b-story.jpg"
 },
 {
  "id": "vinncorp-story",
  "type": "story",
  "company": "Vinncorp",
  "url": "https://vinncorp.com/case-study/8x8-seo-cro",
  "title": "8x8’s Growth with VinnCorp’s CRO and SEO Optimization",
  "img": "/lp-examples/exa/story/vinncorp-story.jpg"
 },
 {
  "id": "unveild-story",
  "type": "story",
  "company": "Unveild",
  "url": "https://www.unveild.ai/case-studies/how-unveild-drives-215k-in-quarterly-incremental-revenue-for-ten-thousand",
  "title": "How Unveild Drives $215K in Quarterly Incremental Revenue for Ten Thousand",
  "img": "/lp-examples/exa/story/unveild-story.jpg"
 },
 {
  "id": "sundayapp-story",
  "type": "story",
  "company": "Sundayapp",
  "url": "https://sundayapp.com/how-parched-hospitality-group-grew-top-line-revenue-10-with-sunday",
  "title": "How Parched Hospitality Group Grew Top-Line Revenue 10% with sunday",
  "img": "/lp-examples/exa/story/sundayapp-story.jpg"
 },
 {
  "id": "contentful-campaign",
  "type": "webinar",
  "company": "Contentful",
  "url": "https://ctfl.io/4irvXja",
  "title": "Vercel Security Checkpoint",
  "img": "/lp-examples/ads/campaign/contentful-campaign.jpg"
 },
 {
  "id": "lattice-campaign",
  "type": "webinar",
  "company": "Lattice",
  "url": "https://www.youtube.com/watch?v=F2-2aPvvbWo",
  "title": "Lattice Security Seminar: Preparing for the EU CRA - YouTube",
  "img": "/lp-examples/ads/campaign/lattice-campaign.jpg"
 },
 {
  "id": "hiya-webinar",
  "type": "webinar",
  "company": "Hiya",
  "url": "https://www.hiya.com/lp/webinar-series-intro-to-hiya-branded-call",
  "title": "Webinar Series: Intro to Hiya Branded Call",
  "img": "/lp-examples/ads/webinar/hiya-webinar.jpg"
 },
 {
  "id": "wanclouds-webinar",
  "type": "webinar",
  "company": "Wanclouds",
  "url": "https://www.wanclouds.net/amazon-connect-webinar",
  "title": "Amazon Connect Webinar Registration Form | Wanclouds",
  "img": "/lp-examples/exa/webinar/wanclouds-webinar.jpg"
 },
 {
  "id": "creatio-webinar",
  "type": "webinar",
  "company": "Creatio",
  "url": "https://www.creatio.com/page/strategic-partner-webinar",
  "title": "Strategic Partner Webinar | 14.04.2026 | Creatio",
  "img": "/lp-examples/exa/webinar/creatio-webinar.jpg"
 },
 {
  "id": "uptiq-webinar",
  "type": "webinar",
  "company": "Uptiq",
  "url": "https://www.uptiq.ai/webinars/live-ai-build-prompt-to-governed-audited-workflow",
  "title": "Live AI Build: Prompt to Governed Workflow | Uptiq",
  "img": "/lp-examples/exa/webinar/uptiq-webinar.jpg"
 },
 {
  "id": "getsalesman-webinar",
  "type": "webinar",
  "company": "Getsalesman",
  "url": "https://getsalesman.ai/webinar",
  "title": "Salesman AI | AI Sales Roleplay to Win More Deals",
  "img": "/lp-examples/exa/webinar/getsalesman-webinar.jpg"
 },
 {
  "id": "conversight-webinar",
  "type": "webinar",
  "company": "Conversight",
  "url": "https://webinar.conversight.ai/agentic-ai-for-netsuite",
  "title": "Webinar | Agentic AI for Netsuite - ConverSight & Salora",
  "img": "/lp-examples/exa/webinar/conversight-webinar.jpg"
 },
 {
  "id": "thryvsummit-webinar",
  "type": "webinar",
  "company": "Thryvsummit",
  "url": "https://register.thryvsummit.com/lp1",
  "title": "Thryv",
  "img": "/lp-examples/exa/webinar/thryvsummit-webinar.jpg"
 },
 {
  "id": "intelepeer-webinar",
  "type": "webinar",
  "company": "Intelepeer",
  "url": "https://demos.intelepeer.ai/registration",
  "title": "Weekly Live Demo",
  "img": "/lp-examples/exa/webinar/intelepeer-webinar.jpg"
 },
 {
  "id": "ffair-webinar",
  "type": "webinar",
  "company": "Ffair",
  "url": "https://www.ffair.io/book-demo",
  "title": "",
  "img": "/lp-examples/exa/webinar/ffair-webinar.jpg"
 },
 {
  "id": "crowdstrike-report",
  "type": "report",
  "company": "CrowdStrike",
  "url": "https://go.crowdstrike.com/State-of-Ransomware-Survey.html",
  "title": "Legacy Defenses Can't Keep Up",
  "img": "/lp-examples/ads/report/crowdstrike-report.jpg"
 },
 {
  "id": "wiz-report",
  "type": "report",
  "company": "Wiz",
  "url": "https://www.wiz.io/guided-tour",
  "title": "Wiz Guided Tour | Explore the Platform in 10 Minutes | Wiz",
  "img": "/lp-examples/ads/report/wiz-report.jpg"
 },
 {
  "id": "chartbeat-report",
  "type": "report",
  "company": "Chartbeat",
  "url": "https://lp.chartbeat.com/2026-publisher-playbook-chartbeat",
  "title": "2026 Publisher Playbook | Chartbeat",
  "img": "/lp-examples/ads/report/chartbeat-report.jpg"
 },
 {
  "id": "datadog-report",
  "type": "report",
  "company": "Datadog",
  "url": "https://www.datadoghq.com/dg/monitor/kubernetes-monitoring-benefits",
  "title": "Datadog Kubernetes Monitoring | Datadog",
  "img": "/lp-examples/ads/report/datadog-report.jpg"
 },
 {
  "id": "endeavoredge-report",
  "type": "report",
  "company": "Endeavoredge",
  "url": "https://www.executive.endeavoredge.com/insights/whitepaper/55323753/2025-b2b-marketing-benchmark-report",
  "title": "2025 B2B Marketing Benchmark Report | ExecutiveEDGE",
  "img": "/lp-examples/exa/report/endeavoredge-report.jpg"
 },
 {
  "id": "fastspring-report",
  "type": "report",
  "company": "Fastspring",
  "url": "https://go.fastspring.com/omdia-report-2026_.rg.html",
  "title": "Omdia and FastSpring’s Massive Annual State of D2C Game Monetization Survey",
  "img": "/lp-examples/exa/report/fastspring-report.jpg"
 },
 {
  "id": "salesperson-report",
  "type": "report",
  "company": "Salesperson",
  "url": "https://www.salesperson.com/day/report",
  "title": "The State of B2B Sales Report | Coming January 2026 | Salesperson.com",
  "img": "/lp-examples/exa/report/salesperson-report.jpg"
 },
 {
  "id": "bakertilly-report",
  "type": "report",
  "company": "Bakertilly",
  "url": "https://www.bakertilly.com/insights/b2b-saas-benchmark-report",
  "title": "Performance metrics: 2025 B2B SaaS benchmark report and interactive display  | B",
  "img": "/lp-examples/exa/report/bakertilly-report.jpg"
 },
 {
  "id": "customergauge-report",
  "type": "report",
  "company": "Customergauge",
  "url": "https://customergauge.com/nps-cx-benchmarks-report",
  "title": "CustomerGauge - We're Gartner's #1 for B2B Voice of Customer",
  "img": "/lp-examples/exa/report/customergauge-report.jpg"
 },
 {
  "id": "directoryup-report",
  "type": "report",
  "company": "Directoryup",
  "url": "https://find-fitness-pros.directoryup.com/ebook-landing-page",
  "title": "Free Ebook Landing Page for Fitness Pros",
  "img": "/lp-examples/exa/report/directoryup-report.jpg"
 },
 {
  "id": "toprankmarketing-report",
  "type": "report",
  "company": "Toprankmarketing",
  "url": "https://www.toprankmarketing.com/guide/b2b-thought-leadership-report-2026",
  "title": "Download The State of B2B Thought Leadership in 2026 Research Report – TopRank® ",
  "img": "/lp-examples/exa/report/toprankmarketing-report.jpg"
 },
 {
  "id": "bizjournals-report",
  "type": "report",
  "company": "Bizjournals",
  "url": "https://biz-resources.bizjournals.com/form/the-6th-annual-b2b-marketing-data-report/w_aaaa7154/bizjournals",
  "title": "The 6th Annual B2B Marketing Data Report Free Report",
  "img": "/lp-examples/exa/report/bizjournals-report.jpg"
 },
 {
  "id": "clickup-roi",
  "type": "roi",
  "company": "ClickUp",
  "url": "https://calculators.clickup.com/agency-profitability",
  "title": "Free Agency Profitability Calculator | ClickUp",
  "img": "/lp-examples/ads/roi/clickup-roi.jpg"
 },
 {
  "id": "intercom-roi",
  "type": "roi",
  "company": "Intercom",
  "url": "https://fin.ai/drlp/gartner-ai-agent-renewals-abm?dl=true",
  "title": "AI Agent ROI: Avoid Churn &amp; Prove Real Value",
  "img": "/lp-examples/ads/roi/intercom-roi.jpg"
 },
 {
  "id": "walkme-roi",
  "type": "roi",
  "company": "Walkme",
  "url": "https://www.walkme.com/value-calculator",
  "title": "WalkMe Value Calculator",
  "img": "/lp-examples/exa/roi/walkme-roi.jpg"
 },
 {
  "id": "impexdocs-roi",
  "type": "roi",
  "company": "Impexdocs",
  "url": "https://offers.impexdocs.com/export-savings-calculator",
  "title": "Export Documentation - Savings Calculator | ImpexDocs",
  "img": "/lp-examples/exa/roi/impexdocs-roi.jpg"
 },
 {
  "id": "planswift-roi",
  "type": "roi",
  "company": "Planswift",
  "url": "https://hub.planswift.com/planswift-roi-calculator",
  "title": "PlanSwift - ROI Calculator",
  "img": "/lp-examples/exa/roi/planswift-roi.jpg"
 },
 {
  "id": "unibound-roi",
  "type": "roi",
  "company": "Unibound",
  "url": "https://unibound.ai/calculator",
  "title": "",
  "img": "/lp-examples/exa/roi/unibound-roi.jpg"
 },
 {
  "id": "trivox-roi",
  "type": "roi",
  "company": "Trivox",
  "url": "https://demos.trivox.ca/demos/roi-calculator",
  "title": "Automation ROI · TRIVOX",
  "img": "/lp-examples/exa/roi/trivox-roi.jpg"
 },
 {
  "id": "workjam-roi",
  "type": "roi",
  "company": "Workjam",
  "url": "https://www.workjam.com/roi-calculator",
  "title": "ROI Calculator - WorkJam",
  "img": "/lp-examples/exa/roi/workjam-roi.jpg"
 },
 {
  "id": "fluxelerate-roi",
  "type": "roi",
  "company": "Fluxelerate",
  "url": "https://fluxelerate.com/roi",
  "title": "Automation ROI Calculator: Hours Saved, Yearly Savings, Payback Period and Fixed",
  "img": "/lp-examples/exa/roi/fluxelerate-roi.jpg"
 },
 {
  "id": "joon-roi",
  "type": "roi",
  "company": "Joon",
  "url": "https://joon.io/time-saver",
  "title": "Time Saver | JOON",
  "img": "/lp-examples/exa/roi/joon-roi.jpg"
 },
 {
  "id": "centahr-roi",
  "type": "roi",
  "company": "Centahr",
  "url": "https://centahr.com/pricing-plan",
  "title": "Centa HR - Pricing Plan",
  "img": "/lp-examples/exa/roi/centahr-roi.jpg"
 },
 {
  "id": "navan-trial",
  "type": "trial",
  "company": "Navan",
  "url": "https://navan.com/sign-up/why-navan-corporate-expense-management",
  "title": "Expense program solution for any company",
  "img": "/lp-examples/ads/trial/navan-trial.jpg"
 },
 {
  "id": "docusign-trial",
  "type": "trial",
  "company": "DocuSign",
  "url": "https://www.docusign.com/trial/free",
  "title": "Docusign Free Trial: Use Docusign for Free",
  "img": "/lp-examples/ads/trial/docusign-trial.jpg"
 },
 {
  "id": "apideck-trial",
  "type": "trial",
  "company": "Apideck",
  "url": "https://www.apideck.com/signup",
  "title": "",
  "img": "/lp-examples/exa/trial/apideck-trial.jpg"
 },
 {
  "id": "productm8-trial",
  "type": "trial",
  "company": "Productm8",
  "url": "https://www.productm8.io/offer-pages/free-trial",
  "title": "Sign Up For Your Free Trial | ProductM8",
  "img": "/lp-examples/exa/trial/productm8-trial.jpg"
 },
 {
  "id": "snowplow-trial",
  "type": "trial",
  "company": "Snowplow",
  "url": "https://snowplow.io/get-started/sign-up",
  "title": "Sign-up for Free",
  "img": "/lp-examples/exa/trial/snowplow-trial.jpg"
 },
 {
  "id": "testpad-trial",
  "type": "trial",
  "company": "Testpad",
  "url": "https://app.testpad.com/signup",
  "title": "Testpad | Sign up for the free trial",
  "img": "/lp-examples/exa/trial/testpad-trial.jpg"
 },
 {
  "id": "workup-trial",
  "type": "trial",
  "company": "Workup",
  "url": "https://app.workup.cloud/Signup1",
  "title": "Workup - Signup - Step 1",
  "img": "/lp-examples/exa/trial/workup-trial.jpg"
 },
 {
  "id": "teamzy-trial",
  "type": "trial",
  "company": "Teamzy",
  "url": "https://app.teamzy.com/Trial.aspx",
  "title": "Teamzy - Sign Up",
  "img": "/lp-examples/exa/trial/teamzy-trial.jpg"
 },
 {
  "id": "opteam-trial",
  "type": "trial",
  "company": "Opteam",
  "url": "https://app.opteam.ai/signup",
  "title": "Create Your Free Account in 60 Seconds | Opteam",
  "img": "/lp-examples/exa/trial/opteam-trial.jpg"
 },
 {
  "id": "teamob-trial",
  "type": "trial",
  "company": "Teamob",
  "url": "https://www.teamob.ai/signup",
  "title": "Start Your Free Trial | TeamOB - 14 Days Free",
  "img": "/lp-examples/exa/trial/teamob-trial.jpg"
 },
 {
  "id": "teamgate-trial",
  "type": "trial",
  "company": "Teamgate",
  "url": "https://www.teamgate.com/trial",
  "title": "Create an Account",
  "img": "/lp-examples/exa/trial/teamgate-trial.jpg"
 },
 {
  "id": "boardable-trial",
  "type": "trial",
  "company": "Boardable",
  "url": "https://boardable.com/start-trial",
  "title": "Boardable",
  "img": "/lp-examples/exa/trial/boardable-trial.jpg"
 },
 {
  "id": "pendo-demo",
  "type": "demo",
  "company": "Pendo",
  "url": "https://go.pendo.io/demo_pendo-products",
  "title": "Pendo | Understand &amp; Guide Users",
  "img": "/lp-examples/ads/demo/pendo-demo.jpg"
 },
 {
  "id": "facton-2636839-demo",
  "type": "demo",
  "company": "FACTON",
  "url": "https://facton-2636839.hs-sites.com/request-a-demo?hsCtaTracking=d9f02519-eae6-4b1c-9d1f-0574034b87d9%7C9ba1fbab-8df1-4792-83a6-7edbced14f7f",
  "title": "Contact | FACTON",
  "img": "/lp-examples/ads/demo/facton-2636839-demo.jpg"
 },
 {
  "id": "chili-piper-demo",
  "type": "demo",
  "company": "Chili Piper",
  "url": "https://www.chilipiper.com/request-demo",
  "title": "See Chili Piper on a funnel like yours",
  "img": "/lp-examples/ads/demo/chili-piper-demo.jpg"
 },
 {
  "id": "niagaranetworks-demo",
  "type": "demo",
  "company": "Niagara Networks",
  "url": "https://info.niagaranetworks.com/en/book-a-demo",
  "title": "Book a Network Visibility Demo - SOC &amp; NOC - Niagara Networks",
  "img": "/lp-examples/ads/demo/niagaranetworks-demo.jpg"
 },
 {
  "id": "corasystems-demo",
  "type": "demo",
  "company": "Cora Systems",
  "url": "https://corasystems.com/lp/request-a-demo",
  "title": "Request a Demo: See antaivo on Your Portfolio | Cora",
  "img": "/lp-examples/ads/demo/corasystems-demo.jpg"
 },
 {
  "id": "tipalti-demo",
  "type": "demo",
  "company": "Tipalti",
  "url": "https://tipalti.com/quickbooks-integration-ptr",
  "title": "Quickbooks Integrated AP Automation",
  "img": "/lp-examples/ads/demo/tipalti-demo.jpg"
 },
 {
  "id": "contractbook-demo",
  "type": "demo",
  "company": "Contractbook",
  "url": "https://contractbook.com/construction-contract-management-software",
  "title": "Construction Contract Management Software | Contractbook",
  "img": "/lp-examples/ads/demo/contractbook-demo.jpg"
 },
 {
  "id": "wiz-demo",
  "type": "demo",
  "company": "Wiz",
  "url": "https://www.wiz.io/demo",
  "title": "Wiz demo: secure your cloud",
  "img": "/lp-examples/demo/wiz-demo.jpg"
 },
 {
  "id": "conga-demo",
  "type": "demo",
  "company": "Conga",
  "url": "https://conga.com/conga-composer-demo",
  "title": "Conga Composer Demo: Generate Documents Faster &amp; Error-Free",
  "img": "/lp-examples/ads/demo/conga-demo.jpg"
 },
 {
  "id": "mixpanel-demo",
  "type": "demo",
  "company": "Mixpanel",
  "url": "https://mixpanel.com/get-demo/free-plan",
  "title": "Mixpanel | Free Analytics, Experimentation, and Session Replay",
  "img": "/lp-examples/ads/demo/mixpanel-demo.jpg"
 },
 {
  "id": "grip-webinar",
  "type": "demo",
  "company": "Grip",
  "url": "https://www.grip.events/get-demo",
  "title": "Grip | AI Event Networking & Matchmaking Platform: Get a Demo",
  "img": "/lp-examples/exa/webinar/grip-webinar.jpg"
 },
 {
  "id": "redpanda-demo",
  "type": "demo",
  "company": "Redpanda",
  "url": "https://www.redpanda.com/demo",
  "title": "",
  "img": "/lp-examples/exa/demo/redpanda-demo.jpg"
 },
 {
  "id": "getjurni-demo",
  "type": "demo",
  "company": "Getjurni",
  "url": "https://getjurni.ai/book-a-call",
  "title": "Your agentic commerce journey starts here.",
  "img": "/lp-examples/exa/demo/getjurni-demo.jpg"
 },
 {
  "id": "cezannehr-demo",
  "type": "demo",
  "company": "Cezannehr",
  "url": "https://cezannehr.com/aw/global-hr",
  "title": "Cezanne | HR Software That Works Your Way",
  "img": "/lp-examples/exa/demo/cezannehr-demo.jpg"
 },
 {
  "id": "reciprocity-demo",
  "type": "demo",
  "company": "Reciprocity",
  "url": "https://info.reciprocity.com/get-a-demo.html",
  "title": "Demo Request Landing Page",
  "img": "/lp-examples/exa/demo/reciprocity-demo.jpg"
 },
 {
  "id": "captiwate-demo",
  "type": "demo",
  "company": "Captiwate",
  "url": "https://www.captiwate.com/demo",
  "title": "Book a demo | Captiwate",
  "img": "/lp-examples/exa/demo/captiwate-demo.jpg"
 },
 {
  "id": "sprinklr-demo",
  "type": "demo",
  "company": "Sprinklr",
  "url": "https://www.sprinklr.com/demo-sprinklr-service",
  "title": "Sprinklr Service: Get Pricing & Personalized Demo",
  "img": "/lp-examples/exa/demo/sprinklr-demo.jpg"
 },
 {
  "id": "mindthehack-demo",
  "type": "demo",
  "company": "Mindthehack",
  "url": "https://mindthehack.ai/demo",
  "title": "",
  "img": "/lp-examples/exa/demo/mindthehack-demo.jpg"
 },
 {
  "id": "cyberhaven-demo",
  "type": "demo",
  "company": "Cyberhaven",
  "url": "https://www.cyberhaven.com/request-demo",
  "title": "Request a Demo: AI Data Security by Cyberhaven",
  "img": "/lp-examples/exa/demo/cyberhaven-demo.jpg"
 },
 {
  "id": "teambridge-demo",
  "type": "demo",
  "company": "Teambridge",
  "url": "https://www.teambridge.com/book-demo",
  "title": "Talk to Us | Teambridge",
  "img": "/lp-examples/exa/demo/teambridge-demo.jpg"
 },
 {
  "id": "amplitude-switch",
  "type": "switch",
  "company": "Amplitude",
  "url": "https://info.amplitude.com/amplitude-vs-mixpanel",
  "title": "Why Companies Choose Amplitude - Deeper Product Intelligence",
  "img": "/lp-examples/ads/switch/amplitude-switch.jpg"
 },
 {
  "id": "navan-switch",
  "type": "switch",
  "company": "Navan",
  "url": "https://navan.com/sign-up/compare/concur-vs-navan-v2",
  "title": "Concur vs. Navan (formerly TripActions) — 2025 Comparison",
  "img": "/lp-examples/ads/switch/navan-switch.jpg"
 },
 {
  "id": "gorgias-switch",
  "type": "switch",
  "company": "Gorgias",
  "url": "https://go.gorgias.com/gorgias-for-apparel",
  "title": "The Conversational AI Platform for Ecommerce",
  "img": "/lp-examples/ads/switch/gorgias-switch.jpg"
 },
 {
  "id": "front-switch",
  "type": "switch",
  "company": "Front",
  "url": "https://front.com/lp/vs-zendesk",
  "title": "Zendesk holding you back?",
  "img": "/lp-examples/switch/front-switch.jpg"
 },
 {
  "id": "rippling-switch",
  "type": "switch",
  "company": "Rippling",
  "url": "https://www.rippling.com/lp/paid-compare-surepayroll",
  "title": "Rippling vs. SurePayroll - Best Alternatives to Sure | Rippling",
  "img": "/lp-examples/ads/switch/rippling-switch.jpg"
 },
 {
  "id": "gusto-switch",
  "type": "switch",
  "company": "Gusto",
  "url": "https://gusto.com/go/compare/gusto-vs-patriot",
  "title": "Just a moment...",
  "img": "/lp-examples/ads/switch/gusto-switch.jpg"
 },
 {
  "id": "contractbook-report",
  "type": "switch",
  "company": "Contractbook",
  "url": "https://contractbook.com/compare/docusign-alternative",
  "title": "Contractbook: DocuSign Alternative",
  "img": "/lp-examples/ads/report/contractbook-report.jpg"
 },
 {
  "id": "paminga-switch",
  "type": "switch",
  "company": "Paminga",
  "url": "https://www.paminga.com/map-switch",
  "title": "Save 20% on Marketing Automation | Paminga",
  "img": "/lp-examples/exa/switch/paminga-switch.jpg"
 },
 {
  "id": "magnetic-switch",
  "type": "switch",
  "company": "Magnetic",
  "url": "https://www.magnetic.app/compare",
  "title": "PM Software Comparison for Professional Services Firms",
  "img": "/lp-examples/exa/switch/magnetic-switch.jpg"
 },
 {
  "id": "1password-switch",
  "type": "switch",
  "company": "1Password",
  "url": "https://1password.com/switch",
  "title": "Change Password Manager & Switch to 1Password | 1Password",
  "img": "/lp-examples/exa/switch/1password-switch.jpg"
 },
 {
  "id": "the-company-os-switch",
  "type": "switch",
  "company": "The-company-os",
  "url": "https://the-company-os.com/salesforce-alternative",
  "title": "The Salesforce alternative for teams under 100",
  "img": "/lp-examples/exa/switch/the-company-os-switch.jpg"
 },
 {
  "id": "gleantap-switch",
  "type": "switch",
  "company": "Gleantap",
  "url": "https://gleantap.com/comparison/gleantap-vs-salesforce",
  "title": "Gleantap vs. Salesforce: Which Is Better for B2C? | Gleantap",
  "img": "/lp-examples/exa/switch/gleantap-switch.jpg"
 },
 {
  "id": "persana-switch",
  "type": "switch",
  "company": "Persana",
  "url": "https://persana.ai/switch-it",
  "title": "Select Clay plan",
  "img": "/lp-examples/exa/switch/persana-switch.jpg"
 },
 {
  "id": "wodify-switch",
  "type": "switch",
  "company": "Wodify",
  "url": "https://www.wodify.com/compare",
  "title": "Easily switch to Wodify from your current gym management software.",
  "img": "/lp-examples/exa/switch/wodify-switch.jpg"
 },
 {
  "id": "ramp-try",
  "type": "try",
  "company": "Ramp",
  "url": "https://try.ramp.com/",
  "title": "Paid landing page with product walk-through",
  "img": "/lp-examples/try/ramp-try.jpg"
 },
 {
  "id": "close-try",
  "type": "try",
  "company": "Close",
  "url": "https://close.com/demo",
  "title": "",
  "img": "/lp-examples/exa/try/close-try.jpg"
 },
 {
  "id": "dot-try",
  "type": "try",
  "company": "Dot",
  "url": "https://dot.vu/marketplace/collection/Landing-Pages/template/interactive-promotions",
  "title": "Dot.vu | Marketplace",
  "img": "/lp-examples/exa/try/dot-try.jpg"
 },
 {
  "id": "bagisto-try",
  "type": "try",
  "company": "Bagisto",
  "url": "https://demo.bagisto.com/saas",
  "title": "Your Multi-Tenant SaaS E-commerce Demo",
  "img": "/lp-examples/exa/try/bagisto-try.jpg"
 },
 {
  "id": "inplass-try",
  "type": "try",
  "company": "Inplass",
  "url": "https://www.inplass.com/demo",
  "title": "iNPLASS — Let's Hotel",
  "img": "/lp-examples/exa/try/inplass-try.jpg"
 },
 {
  "id": "salesforce-try",
  "type": "try",
  "company": "Salesforce",
  "url": "https://www.salesforce.com/products/demos/interactive-portfolio",
  "title": "Test Drive Salesforce with an Interactive Demo | Salesforce",
  "img": "/lp-examples/exa/try/salesforce-try.jpg"
 },
 {
  "id": "walnut-try",
  "type": "try",
  "company": "Walnut",
  "url": "https://www.walnut.io/personalized-interactive-demos",
  "title": "Interactive Demos, Built by AI | Walnut",
  "img": "/lp-examples/exa/try/walnut-try.jpg"
 },
 {
  "id": "hinge-health-salesforce-one",
  "type": "one",
  "company": "Hinge Health",
  "target": "Salesforce",
  "url": "https://www.hingehealth.com/for/salesforce",
  "title": "Hinge Health for Salesforce",
  "img": "/lp-examples/one/hinge-health-salesforce-one.jpg"
 },
 {
  "id": "hinge-health-google-one",
  "type": "one",
  "company": "Hinge Health",
  "target": "Google",
  "url": "https://www.hingehealth.com/for/google",
  "title": "Hinge Health for Google",
  "img": "/lp-examples/one/hinge-health-google-one.jpg"
 },
 {
  "id": "notion-y-combinator-one",
  "type": "one",
  "company": "Notion",
  "target": "Y Combinator",
  "url": "https://www.notion.com/startups/yc",
  "title": "Notion for YC startups",
  "img": "/lp-examples/one/notion-y-combinator-one.jpg"
 },
 {
  "id": "vanta-y-combinator-one",
  "type": "one",
  "company": "Vanta",
  "target": "Y Combinator",
  "url": "https://www.vanta.com/lp/yc",
  "title": "YC + Vanta",
  "img": "/lp-examples/one/vanta-y-combinator-one.jpg"
 },
 {
  "id": "example-shopify-one",
  "type": "one",
  "company": "Example",
  "target": "Shopify",
  "url": "",
  "title": "Made with the 1:1 template for Shopify",
  "img": "/lp-examples/one/example-shopify-one.jpg"
 },
 {
  "id": "example-datadog-one",
  "type": "one",
  "company": "Example",
  "target": "Datadog",
  "url": "",
  "title": "Made with the 1:1 template for Datadog",
  "img": "/lp-examples/one/example-datadog-one.jpg"
 },
 {
  "id": "example-canva-one",
  "type": "one",
  "company": "Example",
  "target": "Canva",
  "url": "",
  "title": "Made with the 1:1 template for Canva",
  "img": "/lp-examples/one/example-canva-one.jpg"
 }
];
