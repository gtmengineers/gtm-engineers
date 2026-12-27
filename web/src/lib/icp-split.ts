// "Who do you sell to?" → one or more ICPs, in plain code (no AI: the customer's AI may not be connected during setup).
// "Legal ops at mid-market companies, procurement heads at big enterprises in the US and UK, and founders of small
// startups" → three ICPs. Titles are kept as typed (all of them); size, countries and industries only when said.
// Used by the setup chat (cards) and by the server when it seeds ICPs from onboarding (pipeline/outbound/icps.ts).

export interface IcpDraft { name: string; titles: string[]; employees_min?: number; employees_max?: number; countries?: string[]; industries?: string[] }

// What follows a title and says which companies: "at", "in", "from", "for", "within", and "of" before company words
// ("founders of small startups", but not "Heads of IT").
const COMPANYISH = "(?:small|mid|medium|large|big|enterprise|startups?|companies|company|firms?|businesses|b2b|b2c|saas|\\d|the\\s+(?:us|uk|usa))";
const QUAL = new RegExp(`\\s+(?:at|in|from|for|within|of(?=\\s+${COMPANYISH}))\\s+`, "i");
// A chunk that names a buyer: starts a new ICP after one that already said which companies.
const TITLE_WORD = /\b(heads?|vps?|vice president|directors?|managers?|chiefs?|founders?|co-founders?|ceos?|cfos?|ctos?|cmos?|coos?|cros?|cios?|cisos?|cpos?|owners?|leads?|leaders?|presidents?|partners?|officers?|counsel|ops|operations|buyers?|engineers?|recruiters?|marketers?|admins?|administrators?|principals?|gms?|teams?|executives?|analysts?|specialists?|coordinators?|attorneys?|lawyers?|controllers?|procurement|purchasing|legal|finance|hr|it|sales|marketing|security|revops|people|engineering|product|support|compliance|risk|ops|growth|it)\b/i;

const COUNTRY: [RegExp, string][] = [
  [/\b(?:the\s+)?(?:u\.?s\.?a?\.?|united states|america|north america)(?![a-z])/i, "United States"],
  [/\b(?:the\s+)?(?:u\.?k\.?|united kingdom|britain|great britain|england)(?![a-z])/i, "United Kingdom"],
  [/\bcanada\b/i, "Canada"], [/\bgermany\b/i, "Germany"], [/\bfrance\b/i, "France"], [/\bnetherlands\b/i, "Netherlands"],
  [/\bspain\b/i, "Spain"], [/\bitaly\b/i, "Italy"], [/\bireland\b/i, "Ireland"], [/\bsweden\b/i, "Sweden"], [/\baustralia\b/i, "Australia"],
  [/\bnew zealand\b/i, "New Zealand"], [/\bsingapore\b/i, "Singapore"], [/\bindia\b/i, "India"], [/\bjapan\b/i, "Japan"], [/\bisrael\b/i, "Israel"],
  [/\bswitzerland\b/i, "Switzerland"], [/\bmexico\b/i, "Mexico"], [/\bbrazil\b/i, "Brazil"], [/\b(?:uae|united arab emirates)\b/i, "United Arab Emirates"],
];
// Industries as Find names them; only when the words are there.
const INDUSTRY: [RegExp, string][] = [
  [/\b(?:software|saas)\b/i, "Software"], [/\b(?:it|tech|technology)\b/i, "Information Technology"], [/\b(?:law firms?|legal)\b/i, "Legal services"],
  [/\b(?:banks?|banking|fintech|finance|financial)\b/i, "Finance and Banking"], [/\binsurance|insurers?\b/i, "Insurance"],
  [/\b(?:healthcare|health|hospitals?|clinics?|pharma\w*|biotech)\b/i, "Health and Pharmaceuticals"], [/\bmanufactur\w*/i, "Manufacturing"],
  [/\b(?:retail|retailers|ecommerce|e-commerce|dtc)\b/i, "Retail"], [/\b(?:agenc(?:y|ies)|marketing)\b/i, "Marketing & Advertising"],
  [/\b(?:logistics|transport\w*|shipping|freight)\b/i, "Transportation and Logistics"], [/\b(?:real estate|property)\b/i, "Real Estate"],
  [/\bconstruction\b/i, "Construction"], [/\b(?:schools?|universit(?:y|ies)|education|edtech)\b/i, "Education"], [/\bnon-?profits?\b/i, "Non-profit"],
  [/\b(?:government|public sector)\b/i, "Government"], [/\b(?:hotels?|hospitality|restaurants?)\b/i, "Hospitality"], [/\b(?:energy|utilit(?:y|ies))\b/i, "Energy and Utilities"],
  [/\b(?:consult\w*|accounting|professional services)\b/i, "Professional and Business Services"], [/\bmedia|publish\w*\b/i, "Media and Publishing"], [/\btelecom\w*/i, "Telecommunications"],
];

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const clean = (s: string) => s.replace(/\s+/g, " ").replace(/^[\s,.;:–-]+|[\s,.;:–-]+$/g, "").replace(/^(?:and|or|also|plus)\s+/i, "").trim();
const hasQual = (s: string) => QUAL.test(` ${s} `);
// Lead-ins people type before the buyers: "We sell to …", "Our customers are …", "Mostly …".
const LEAD_IN = /^(?:(?:we|i)\s+(?:\w+ly\s+)?(?:sell|market|go|cater)\s+(?:\w+ly\s+)?(?:to|after)\s+|(?:our|my)\s+(?:main\s+|ideal\s+|target\s+)?(?:buyers?|customers?|clients?|icps?|audience|market)\s+(?:are|is|include)\s+(?:mostly\s+|mainly\s+)?|(?:mostly|mainly|primarily|usually)\s+)/i;
const stripLeadIn = (s: string) => { let t = s.trim(), prev = ""; while (t !== prev) { prev = t; t = t.replace(LEAD_IN, "").trim(); } return t; };

/** Size from words or numbers: "small startups" 11–50, "mid-market" 201–1,000, "enterprises" 1,001+, "50–200 person" 50–200. */
function sizeOf(t: string): { employees_min?: number; employees_max?: number } {
  const n = t.replace(/(\d),(\d{3})/g, "$1$2").match(/(\d+)\s*(k)?\s*(?:-|–|to)\s*(\d+)\s*(k)?\s*(?:\+\s*)?(?:people|person|employees?|staff|seats?)?/i);
  if (n) { const a = Number(n[1]) * (n[2] ? 1000 : 1), b = Number(n[3]) * (n[4] ? 1000 : 1); if (a > 0 && b >= a) return { employees_min: a, employees_max: b }; }
  const plus = t.replace(/(\d),(\d{3})/g, "$1$2").match(/(\d+)\s*(k)?\s*\+\s*(?:people|person|employees?|staff)?/i) ?? t.match(/(?:over|more than)\s+(\d+)\s*(k)?\s*(?:people|employees|staff)/i);
  if (plus) return { employees_min: Number(plus[1]) * (plus[2] ? 1000 : 1), employees_max: 1000000 };
  // Several size words (a merged line): the first one said wins.
  const words: [RegExp, { employees_min: number; employees_max: number }][] = [
    [/\b(?:enterprises?|large|big|fortune\s*\d+|global 2000)\b/i, { employees_min: 1001, employees_max: 1000000 }],
    [/\bmid[\s-]?(?:market|size[d]?|sized)\b|\bmidsize\b|\bmedium\b/i, { employees_min: 201, employees_max: 1000 }],
    [/\b(?:small|startups?|smbs?|smes?|early[\s-]stage|seed)\b/i, { employees_min: 11, employees_max: 50 }],
  ];
  const hit = words.map(([re, v]) => [t.search(re), v] as const).filter(([i]) => i >= 0).sort((a, b) => a[0] - b[0])[0];
  if (hit) return { ...hit[1] };
  return {};
}

/** Pieces in order: [text, how it was joined to the one before: "strong" (; or new line), "comma", "and"]. */
function pieces(text: string): [string, "strong" | "comma" | "and"][] {
  const out: [string, "strong" | "comma" | "and"][] = [];
  for (const [i, part] of text.split(/\s*(?:;|\n)\s*/).entries()) {
    const commas = part.split(/\s*,\s*/);
    commas.forEach((c, j) => {
      const ands = c.split(/\s+(?:and|&|plus|as well as)\s+/i);
      ands.forEach((a, k) => out.push([a, k > 0 ? "and" : j > 0 ? "comma" : i > 0 ? "strong" : "strong"]));
    });
  }
  return out.filter(([t]) => clean(t));
}

/** Split a "Who do you sell to?" answer into ICPs. `country`: the main market, used when an ICP names none. */
export function splitIcps(text: string, opts: { country?: string } = {}): IcpDraft[] {
  const src = String(text ?? "").replace(/\s+/g, " ").replace(/(\d),(\d{3})/g, "$1$2").trim();
  if (!src) return [];
  // Group the pieces: a piece starts a new ICP when the group so far already says which companies and this piece names
  // a buyer of its own ("…, and founders of small startups"); places, sizes and title lists stay in their group.
  const groups: string[] = [];
  for (const [t, how] of pieces(src)) {
    const p = clean(stripLeadIn(clean(t))); if (!p) continue;
    const prev = groups[groups.length - 1];
    // A piece that only gives a size ("50-500 people", "200+ employees") or a place stays with its buyer (owner's walk,
    // 10 Dec: "…software companies, 50-500 people, in the US" made a second buyer called "50-500 people").
    const sizeOnly = /^(?:with\s+)?(?:\d[\d.,]*\s*k?\s*(?:-|–|to)\s*\d[\d.,]*\s*k?\+?|\d[\d.,]*\s*k?\+?|over \d[\d.,]*\s*k?|under \d[\d.,]*\s*k?)\s*(?:people|employees|staff|heads|person)?(?:\s+(?:companies|teams|orgs|organi[sz]ations))?(?:,?\s+(?:in|across)\s+.+)?$/i.test(p);
    const isNew = !prev || (how === "strong" && hasQual(prev)) || (!sizeOnly && hasQual(prev) && TITLE_WORD.test(p.split(QUAL)[0]!) && !COUNTRY.some(([re]) => re.test(p) && clean(p.replace(re, "")) === ""));
    if (isNew) groups.push(p);
    else groups[groups.length - 1] = `${prev}${how === "comma" ? ", " : " and "}${p}`;
  }
  const main = opts.country && !/^(global|worldwide|any)/i.test(opts.country) ? opts.country.trim() : "";
  return groups.map((g) => {
    const [who0, ...restParts] = g.split(QUAL);
    const rest = restParts.join(" ");
    const who = clean(who0 ?? "");
    const titles = [...new Set(who.split(/\s*(?:,|;|\/|&|\band\b|\bor\b)\s*/i).map(clean).filter((x) => x && x.length <= 60).map(cap))].slice(0, 12);
    const countries = [...new Set(COUNTRY.filter(([re]) => re.test(rest)).map(([, c]) => c))];
    const industries = [...new Set(INDUSTRY.filter(([re]) => re.test(rest)).map(([, c]) => c))];
    const d: IcpDraft = { name: cap(g).slice(0, 80), titles, ...sizeOf(rest) };
    if (countries.length) d.countries = countries; else if (main) d.countries = [main];
    if (industries.length) d.industries = industries;
    return d;
  }).filter((d) => d.titles.length || d.countries || d.employees_min);
}

/** "Legal ops at mid-market companies" → "Legal ops, mid-market"; short names for the cards. */
export function shortIcpName(d: IcpDraft): string {
  const who = d.titles.slice(0, 2).join(" and ") || "Buyers";
  const size = d.employees_min === undefined ? "" : d.employees_min >= 1000 ? "enterprise" : d.employees_min >= 201 ? "mid-market" : d.employees_max !== undefined && d.employees_max <= 50 ? "small companies" : `${d.employees_min}–${d.employees_max} people`;
  return [who, size].filter(Boolean).join(", ").slice(0, 80);
}

/** Suggestions for the setup chat's ICP cards (anything else can be typed). */
export const ICP_COUNTRIES = [...new Set(COUNTRY.map(([, c]) => c))];
export const ICP_INDUSTRIES = [...new Set(INDUSTRY.map(([, c]) => c))].sort();
/** Size bands for the cards, as min–max employees. */
export const ICP_SIZES: [string, number, number][] = [["1–10", 1, 10], ["11–50", 11, 50], ["51–200", 51, 200], ["201–1,000", 201, 1000], ["1,001+", 1001, 1000000]];
export const sizeLabel = (min?: number, max?: number) => min === undefined ? "Any size" : ICP_SIZES.find(([, a, b]) => a === min && b === max)?.[0] ?? (max && max < 1000000 ? `${min.toLocaleString("en-US")}–${max.toLocaleString("en-US")}` : `${min.toLocaleString("en-US")}+`);
