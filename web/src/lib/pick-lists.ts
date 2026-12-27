// Lists for Company context pickers. Industries follow LinkedIn's B2B industry names; countries come from
// ISO codes named by the browser (Intl.DisplayNames), so every country is there in plain English.
export const INDUSTRIES = [
  "Accounting", "Advertising Services", "Architecture and Planning", "Automotive", "Aviation and Aerospace", "Banking", "Biotechnology",
  "Business Consulting and Services", "Chemical Manufacturing", "Civil Engineering", "Computer and Network Security", "Computer Hardware",
  "Construction", "Consumer Goods", "Design Services", "E-Learning", "Education", "Energy", "Engineering Services", "Environmental Services",
  "Events Services", "Financial Services", "Food and Beverage", "Government Administration", "Higher Education", "Hospitality",
  "Hospitals and Health Care", "Human Resources Services", "Industrial Machinery", "Information Technology and Services", "Insurance",
  "Investment Management", "IT Services and IT Consulting", "Law Practice", "Legal Services", "Logistics and Supply Chain", "Manufacturing",
  "Marketing Services", "Media and Publishing", "Medical Devices", "Mining", "Non-profit Organizations", "Oil and Gas", "Pharmaceuticals",
  "Professional Services", "Public Relations", "Real Estate", "Recruiting and Staffing", "Renewable Energy", "Research Services", "Retail",
  "Security and Investigations", "Semiconductors", "Software Development", "Staffing and Recruiting", "Telecommunications",
  "Transportation", "Travel", "Utilities", "Venture Capital and Private Equity", "Wellness and Fitness", "Wholesale",
];
const ISO = "AD AE AF AG AL AM AO AR AT AU AZ BA BB BD BE BF BG BH BI BJ BN BO BR BS BT BW BY BZ CA CD CF CG CH CI CL CM CN CO CR CU CV CY CZ DE DJ DK DM DO DZ EC EE EG ER ES ET FI FJ FM FR GA GB GD GE GH GM GN GQ GR GT GW GY HK HN HR HT HU ID IE IL IN IQ IR IS IT JM JO JP KE KG KH KI KM KN KR KW KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MG MH MK ML MM MN MO MR MT MU MV MW MX MY MZ NA NE NG NI NL NO NP NR NZ OM PA PE PG PH PK PL PR PS PT PW PY QA RO RS RU RW SA SB SC SD SE SG SI SK SL SM SN SO SR SS ST SV SY SZ TD TG TH TJ TL TM TN TO TR TT TV TW TZ UA UG US UY UZ VA VC VE VN VU WS YE ZA ZM ZW".split(" ");
let countries: string[] | null = null;
export function COUNTRIES(): string[] {
  if (countries) return countries;
  try { const d = new Intl.DisplayNames(["en"], { type: "region" }); countries = ISO.map((c) => d.of(c) ?? c).sort((a, b) => a.localeCompare(b)); }
  catch { countries = ["United States", "United Kingdom", "Canada", "Australia", "India", "Germany", "France", "Netherlands", "Singapore", "United Arab Emirates"]; }
  return countries;
}
export const TITLES = [
  "CEO", "Founder", "Co-founder", "COO", "CFO", "CTO", "CIO", "CISO", "CMO", "CRO", "Chief People Officer", "VP Sales", "VP Marketing",
  "VP Engineering", "VP Operations", "VP Finance", "Head of Sales", "Head of Marketing", "Head of Growth", "Head of Operations",
  "Head of IT", "Head of Security", "Head of Engineering", "Head of Product", "Head of People", "Head of Legal", "General Counsel",
  "Legal Counsel", "Director of Sales", "Director of Marketing", "Director of IT", "Director of Operations", "IT Manager",
  "Security Manager", "Marketing Manager", "Sales Manager", "Operations Manager", "Procurement Manager", "Finance Manager", "HR Manager",
];
export const TECH = [
  "Salesforce", "HubSpot", "Pipedrive", "Zoho CRM", "Microsoft Dynamics", "Slack", "Microsoft Teams", "Google Workspace", "Microsoft 365",
  "Notion", "Confluence", "Jira", "Asana", "Monday.com", "Zendesk", "Intercom", "Freshdesk", "Shopify", "WordPress", "Webflow", "AWS",
  "Microsoft Azure", "Google Cloud", "Okta", "CrowdStrike", "Palo Alto Networks", "Splunk", "Datadog", "ServiceNow", "Workday", "SAP",
  "Oracle", "NetSuite", "QuickBooks", "Xero", "Stripe", "DocuSign", "Gong", "Outreach", "Salesloft", "Marketo", "Mailchimp", "Segment", "Snowflake",
];
export const SIZES: [string, number, number | null][] = [["1–10", 1, 10], ["11–50", 11, 50], ["51–200", 51, 200], ["201–500", 201, 500], ["501–1,000", 501, 1000], ["1,001–5,000", 1001, 5000], ["5,001–10,000", 5001, 10000], ["10,000+", 10001, null]];
export const NEVER = ["Competitors", "Existing customers", "Open deals", "Partners", "Past customers", "Investors"];
