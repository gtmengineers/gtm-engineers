// Import a file: which table column each file column goes to (Outbound row 18). The standard fields every
// later column reads (Company, Domain, Name, Email…) are guessed from the header, so "Company Name" fills Company and
// "Website" fills Domain instead of becoming new columns nobody reads.

export type Field = { key: string; name: string };

/** The standard fields, in the order they show in the "Goes to" menu. */
export const STANDARD: Field[] = [
  { key: "company", name: "Company" },
  { key: "domain", name: "Domain" },
  { key: "full_name", name: "Name" },
  { key: "first_name", name: "First name" },
  { key: "last_name", name: "Last name" },
  { key: "title", name: "Title" },
  { key: "email", name: "Email" },
  { key: "linkedin", name: "LinkedIn" },
  { key: "phone", name: "Phone" },
  { key: "employees", name: "Employees" },
  { key: "country", name: "Country" },
];

const GUESS: [string, RegExp][] = [
  ["email", /^(work |business |professional )?e-?mail( address)?$/],
  ["domain", /^(company )?(domain|website|web site|url|site|company url|homepage)$/],
  ["company", /^(company|company name|organization|organisation|account|account name|business|employer)$/],
  ["full_name", /^(name|full name|contact|contact name|person|lead name)$/],
  ["first_name", /^(first|first name|firstname|given name)$/],
  ["last_name", /^(last|last name|lastname|surname|family name)$/],
  ["title", /^(title|job title|jobtitle|position|role)$/],
  ["linkedin", /^(linkedin|linkedin url|linkedin profile|person linkedin url|profile url|li url)$/],
  ["phone", /^(phone|phone number|mobile|mobile phone|cell)$/],
  ["employees", /^(employees|employee count|# employees|headcount|company size|size)$/],
  ["country", /^(country|hq country|location country)$/],
];

const norm = (h: string) => h.trim().toLowerCase().replace(/[_\s]+/g, " ").replace(/[^a-z0-9# ]/g, "").trim();

/** The best guess for each header: an existing column with the same name or key, else a standard field, else "" (a new
 *  column under its own header). Each target is used once; the first header wins. */
export function guessMapping(headers: string[], existing: Field[] = []): string[] {
  const used = new Set<string>();
  return headers.map((h) => {
    const n = norm(h);
    const same = existing.find((c) => norm(c.name) === n || norm(c.key) === n);
    const to = same?.key ?? GUESS.find(([, re]) => re.test(n))?.[0] ?? "";
    if (!to || used.has(to)) return "";
    used.add(to);
    return to;
  });
}

/** The records to send: each kept header's value under its target key (or the header itself for a new column). */
export function mapRows(headers: string[], lines: string[][], to: string[], keep: boolean[]): Record<string, string>[] {
  const cols = headers.map((h, i) => [to[i] || h, i] as const).filter(([, i]) => keep[i]);
  return lines.map((l) => Object.fromEntries(cols.map(([k, i]) => [k, l[i] ?? ""])));
}
