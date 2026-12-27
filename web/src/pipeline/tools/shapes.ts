// What each More-tools tool really returns, as rows people can read and open. Each tool has a reader
// for its real response (written from the data catalog's example response for that tool, kept in examples.json); the
// same reader shows the sample until live data is on ("Sample: a real result for …") and reads live answers after.
// A row: a title, who/where it's from, the text, the original link, a picture, a date, numbers with names, other facts.
import EXAMPLES from "./examples.json";

export type View = { title: string; by?: string; text?: string; url?: string; image?: string; date?: string; stats: [string, string][]; facts: [string, string][]; brands?: string[]; sources?: { title: string; url: string }[] };
type Reader = (b: any, input?: Record<string, unknown>) => View[];

// ---- helpers --------------------------------------------------------------------------------------------------------------
const get = (o: any, p: string): any => p.split(".").reduce((x, k) => (x == null ? undefined : x[k]), o);
const arr = (o: any, p: string): any[] => { const v = p ? get(o, p) : o; return Array.isArray(v) ? v : []; };
const s = (v: unknown) => (v == null ? "" : String(v)).trim();
const num = (v: unknown) => (typeof v === "number" ? v.toLocaleString("en-US") : s(v));
const date = (v: unknown) => {
  if (v == null || v === "") return undefined;
  if (typeof v === "number") { const ms = v > 1e12 ? v : v * 1000; return new Date(ms).toISOString().slice(0, 10); }
  const t = s(v); const d = new Date(t); return isNaN(d.getTime()) ? t : d.toISOString().slice(0, 10);
};
const link = (v: unknown) => { const t = s(v); if (!t) return undefined; return /^https?:\/\//.test(t) ? t : /^[a-z0-9-]+(\.[a-z0-9-]+)+(\/|$)/i.test(t) ? `https://${t}` : undefined; };
const stats = (...p: [string, unknown][]): [string, string][] => p.filter(([, v]) => v !== undefined && v !== null && v !== "").map(([k, v]) => [k, num(v)]);
const facts = (...p: [string, unknown][]): [string, string][] => p.filter(([, v]) => v !== undefined && v !== null && s(v) !== "" && s(v) !== "None" && s(v) !== "N/A").map(([k, v]) => [k, Array.isArray(v) ? v.filter((x) => typeof x !== "object").join(", ") : s(v)]);
const clean = (t: unknown) => s(t).replace(/<[^>]+>/g, " ").replace(/&nbsp;/g, " ").replace(/&amp;/g, "&").replace(/\s+\n/g, "\n").replace(/[ \t]+/g, " ").trim();
const tasks = (b: any) => arr(b, "tasks.0.result.0.items");
const pct = (v: unknown) => (typeof v === "number" ? `${Math.round(v * 10) / 10}%` : s(v));

/** Brands an AI answer names: the bold names in its text, in the order named (what the answer itself highlights). */
export function brandsIn(md: string): string[] {
  const out: string[] = [];
  for (const m of md.matchAll(/\*\*([^*\n]{2,40})\*\*/g)) {
    const n = m[1]!.replace(/[:.]$/, "").trim();
    if (!/^[A-Z]/.test(n) || /^\d/.test(n) || n.split(/\s+/).length > 4 || /^(Quick|Best|Key|Note|Before|Choose|Pros|Cons|Summary|Bottom line|Recommendation)/i.test(n)) continue;
    if (!out.some((x) => x.toLowerCase() === n.toLowerCase())) out.push(n);
  }
  return out.slice(0, 12);
}
const answer = (name: string, text: string, sources: { title: string; url: string }[], asked?: string): View =>
  ({ title: name, by: asked ? `Asked: ${asked}` : undefined, text: text.trim(), stats: stats(["Sources", sources.length || undefined]), facts: [], brands: brandsIn(text), sources });

// ---- one reader per tool ---------------------------------------------------------------------------------------------------
const company = (x: any, name: string, site: string, more: [string, unknown][] = []): View => ({ title: s(get(x, name)), url: link(get(x, site)), stats: [], facts: facts(["Website", get(x, site)], ...more) });
const READ: Record<string, Reader> = {
  // Outbound
  "companies-search": (b) => arr(b, "data").map((x) => company(x, "name", "website", [["Category", x.product_category], ["Status", x.company_status]])),
  "companies-similar": (b) => arr(b, "data").map((x) => company(x, "name", "website_url", [["Industry", x.industries]])),
  "companies-enrich": (b) => { const c = b?.company ?? b; return c?.name ? [{ title: s(c.name), url: link(c.website ?? c.domain), text: s(c.about), stats: stats(["On LinkedIn", c.employees_on_linkedin]), facts: facts(["Founded", c.founded_year], ["Industry", c.industry], ["Size", c.size], ["HQ", [get(c, "hq.city"), get(c, "hq.country_code")].filter(Boolean).join(", ")], ["LinkedIn", c.linkedin_url]) }] : []; },
  "companies-tech-stack": (b) => arr(b, "data").map((x) => ({ title: s(get(x, "technology.name")), by: s(get(x, "technology.category")), stats: stats(["Jobs naming it", x.jobs], ["Last 30 days", x.jobs_last_30_days]), facts: facts(["Confidence", x.confidence], ["First seen", date(x.first_date_found)], ["Last seen", date(x.last_date_found)]) })),
  "companies-tech-stack-users": (b) => { const inc = arr(b, "included"); const nm = (id: string) => inc.find((i) => i.id === id)?.attributes; return arr(b, "data").map((x) => { const c = nm(get(x, "relationships.company.data.id")); return { title: s(c?.company_name ?? c?.domain ?? "A company"), url: link(c?.domain), stats: [], facts: facts(["Website", c?.domain], ["First seen", date(get(x, "attributes.first_seen_at"))], ["Last seen", date(get(x, "attributes.last_seen_at"))]) }; }); },
  "companies-funding": (b) => arr(b, "data").map((x) => ({ title: `${(s(get(x, "attributes.financing_type")) || "funding").replace(/^./, (c) => c.toUpperCase())} · ${s(get(x, "attributes.amount")) || "amount not given"}`, date: date(get(x, "attributes.effective_date")), url: link(arr(x, "attributes.source_urls")[0]), stats: [], facts: facts(["Kind", arr(x, "attributes.categories")]) })),
  "companies-headcount-trend": (b) => arr(b, "history").map((x) => ({ title: `${num(x.observed_employee_count)} people`, date: date(x.date), stats: stats(["Sales", get(x, "department_headcount.sales")], ["Marketing", get(x, "department_headcount.marketing")], ["Finance", get(x, "department_headcount.finance")], ["Engineering", get(x, "department_headcount.engineering_technical")], ["Operations", get(x, "department_headcount.operations")]), facts: facts(["Size", x.employee_count_range]) })),
  "companies-jobs": (b) => arr(b, "jobs").map((x) => ({ title: s(x.title), by: s(x.company_name), url: link(x.absolute_url), date: date(x.first_published ?? x.updated_at), stats: [], facts: facts(["Location", get(x, "location.name")]) })),
  "companies-jobs-search": (b) => arr(b, "jobs").map((x) => ({ title: s(x.job_title), by: s(x.company_name), url: link(x.application_link), date: date(x.date_posted), text: clean(x.requirements_summary ?? x.description).slice(0, 1200), stats: stats(["Years", get(x, "yoe_range.min")]), facts: facts(["Location", x.location_raw], ["Type", x.location_type], ["Level", x.experience_level], ["Tools named", arr(x, "technologies").slice(0, 6)], ["Company size", get(x, "company_data.size_range.min") ? `${get(x, "company_data.size_range.min")}–${get(x, "company_data.size_range.max") ?? ""}` : undefined], ["Funding", get(x, "company_data.funding_info.type")]) })),
  "companies-buying-intents": (b) => arr(b, "data").map((x) => ({ title: s(get(x, "technology.name")), by: s(get(x, "technology.category")), stats: [], facts: [] })),
  "companies-news": (b) => arr(b, "data").map((x) => ({ title: s(x.title), by: s(x.publisher), url: link(x.url), date: date(x.published_date), text: s(x.ai_summary), stats: stats(["Words", x.word_count]), facts: facts(["Author", x.author], ["Sentiment", x.sentiment], ["Kind", x.article_type], ["Companies named", arr(x, "company_mentions").map((c) => c.name)]) })),
  "companies-founders": (b) => arr(b, "founders").map((x) => ({ title: s(x.fullName), by: s(x.location), url: link(get(x, "URLs.linkedin")), stats: [], facts: facts(["LinkedIn", get(x, "URLs.linkedin")], ["X", get(x, "URLs.twitter")]) })),
  "companies-products": (b) => arr(b, "products").map((x) => ({ title: s(x.name), by: s(x.category), text: s(x.description), url: link(x.url), stats: stats(["Price", x.price != null ? `${x.price} ${s(x.currency)}` : undefined]), facts: facts(["Pricing", x.pricing_model], ["For", arr(x, "target_audience")], ["Features", arr(x, "features")]) })),
  "companies-connections": (b) => { const inc = arr(b, "included"); return arr(b, "data").map((x) => { const c = inc.find((i) => i.id === get(x, "relationships.company2.data.id"))?.attributes ?? inc.find((i) => i.id === get(x, "relationships.company1.data.id"))?.attributes; return { title: s(c?.company_name ?? c?.domain ?? "A company"), by: s(get(x, "attributes.category")).replace(/_/g, " "), url: link(c?.domain), stats: [], facts: facts(["Website", c?.domain], ["Found on", get(x, "attributes.source_url")], ["Seen", date(get(x, "attributes.last_seen_at"))]) }; }); },
  "companies-acquisitions": (b) => arr(b, "acquisitions").map((x) => ({ title: `${s(x.acquirerName)} bought ${s(x.acquireeName)}`, date: date(x.announcedOn), text: s(get(x, "acquireeCompany.description")), url: link(get(x, "acquireeCompany.URLs.website")), stats: [], facts: facts(["Website", get(x, "acquireeCompany.URLs.website")], ["Industries", arr(x, "acquireeCompany.industryList")]) })),
  "companies-website-evolution": (b) => arr(b, "data").map((x) => ({ title: s(get(x, "attributes.url")).replace(/^https?:\/\/(www\.)?/, ""), by: s(get(x, "attributes.category")).replace(/_/g, " "), url: link(get(x, "attributes.url")), date: date(get(x, "attributes.first_seen_at")), stats: [], facts: facts(["First seen", date(get(x, "attributes.first_seen_at"))], ["Last seen", date(get(x, "attributes.last_seen_at"))]) })),
  "companies-linkedin-find": (b) => b?.company_linkedin_url ? [{ title: s(b.company_name), url: link(b.company_linkedin_url), stats: [], facts: facts(["LinkedIn", b.company_linkedin_url]) }] : [],
  "companies-domain-find": (b) => arr(b, "data").map((x) => ({ title: s(x.company_name), url: link(x.domain), image: s(x.logo) || undefined, stats: stats(["Emails found", x.email_count]), facts: facts(["Website", x.domain]) })),
  "companies-email-pattern": (b) => arr(b, "patterns").map((x) => ({ title: s(x.pattern).replace(/\[F\]/g, "{first}").replace(/\[L\]/g, "{last}").replace(/\[FI\]/g, "{f}").replace(/\[LI\]/g, "{l}"), stats: stats(["Used by", pct(x.usagePercentage)]), facts: [] })),
  "companies-emails-list": (b) => arr(b, "data.emails").map((x) => ({ title: s(x.email ?? x), by: s(x.position ?? x.full_name ?? ""), stats: [], facts: facts(["Kind", x.type], ["Name", x.full_name]) })),
  "companies-businesses-search": (b) => arr(b, "data").map((x) => company(x, "name", "website", [["Country", x.country]])),
  "google-serp-maps": (b) => arr(b, "rows").map((x) => ({ title: s(x.name), by: s(x.category), url: link(x.url), stats: stats(["Rating", x.rating], ["Reviews", x.review_count]), facts: facts(["Address", x.address], ["Website", x.website], ["Phone", x.phone]) })),
  "people-search": (b) => arr(b, "data").map((x) => ({ title: [x.first_name, x.last_name].filter(Boolean).join(" "), by: [x.title, x.company_name].filter(Boolean).join(" at "), url: link(x.employee_linkedin), stats: [], facts: facts(["Company website", x.company_url], ["Location", [x.city, x.region_code].filter(Boolean).join(", ")], ["Industry", x.industry]) })),
  "people-enrich": (b) => { const p = b?.data ?? b; return p?.name ? [{ title: s(p.name), by: [p.title, get(p, "company.name")].filter(Boolean).join(" at "), url: link(p.linkedin_url), stats: [], facts: facts(["Email", get(p, "email.value")], ["Phone", get(p, "phone.value")], ["Seniority", get(p, "insight.seniority")], ["Department", get(p, "insight.department")], ["Location", get(p, "insight.location")], ["Company website", get(p, "company.domain")]) }] : []; },
  "linkedin-user-profile": (b) => arr(b, "").slice(0, 1).map((x) => ({ title: s(x.name), by: s(x.position), url: link(x.url), image: s(x.avatar) || undefined, text: s(x.about), stats: stats(["Followers", x.followers], ["Connections", x.connections]), facts: facts(["Company", get(x, "current_company.name")], ["Location", x.city], ["Education", x.educations_details], ["Past roles", arr(x, "experience").slice(0, 4).map((e) => `${s(e.title)}${e.company ? `, ${s(e.company)}` : ""}`)], ["Recent posts", arr(x, "posts").slice(0, 3).map((p) => s(p.title))]) })),
  "people-email-find": (b) => { const p = b?.data ?? b; return get(p, "email.value") ? [{ title: s(get(p, "email.value")), by: s(p.name), stats: [], facts: facts(["Checked", get(p, "email.status")], ["Kind", get(p, "email.kind")]) }] : []; },
  "people-email-verify": (b) => [{ title: s(get(b, "data.status") ?? b?.status).replace(/_/g, " "), stats: [], facts: [] }],
  "people-phone-find": (b) => (b?.phone ? [{ title: s(b.phone), stats: [], facts: [] }] : []),
  "people-signals": (b) => [{ title: b?.job_change_detected ? `Moved to ${s(b.current_company) || "a new company"}` : "No job change found", text: s(b?.summary), stats: [], facts: facts(["Now", get(b, "current_position.title")], ["At", get(b, "current_position.company")], ["Profile", b?.profile_url]) }],
  "people-profile-url": (b) => (b?.result ? [{ title: s(b.result).replace(/^https?:\/\/(www\.)?/, ""), url: link(b.result), stats: [], facts: [] }] : []),
  "linkedin-profile-from-email": (b) => (get(b, "results.linkedin_url") ? [{ title: s(get(b, "results.linkedin_url")), url: link(get(b, "results.linkedin_url")), stats: [], facts: [] }] : []),
  "people-personality-analyze": (b) => [{ title: s(get(b, "assessments.archetype")) || "How to write to them", text: arr(b, "selling.communication.whatToSay").join("\n"), stats: [], facts: facts(["Style", arr(b, "selling.communication.types")], ["Headline", get(b, "source.headline")]) }],
  "hackernews-jobs-hiring": (b) => arr(b, "rows").map((x) => ({ title: s(x.company) || s(x.text).split("|")[0]!.trim(), by: s(x.author), url: link(x.url), date: date(x.posted), text: s(x.text), stats: [], facts: facts(["Role", x.role], ["Location", x.location], ["Salary", x.salary]) })),
  // Search & AI
  "google-keywords-volume": (b) => arr(b, "tasks.0.result").map((x) => ({ title: s(x.keyword), stats: stats(["SV", x.search_volume], ["CPC", x.cpc != null ? `$${x.cpc}` : undefined], ["Competition", x.competition]), facts: [] })),
  "google-keywords-trends": (b) => { const it = tasks(b)[0]; const kws: string[] = arr(it, "keywords"); return arr(it, "data").filter((d) => d && d.date_from).map((d) => ({ title: `${date(d.date_from)} to ${date(d.date_to)}`, stats: kws.map((k, i) => [k, s(arr(d, "values")[i])] as [string, string]), facts: [] })); },
  "google-serp-autocomplete": (b) => arr(b, "suggestions").map((x) => ({ title: s(x.value ?? x), stats: [], facts: [] })),
  "google-domain-overview": (b) => [{ title: "Search traffic", stats: stats(["Keywords", get(b, "organic.count")], ["Monthly visits", get(b, "organic.estimated_traffic")], ["At #1", get(b, "organic.pos_1")], ["Paid keywords", get(b, "paid.count")], ["Ad budget", get(b, "paid.estimated_ad_budget") != null ? `$${num(get(b, "paid.estimated_ad_budget"))}` : undefined]), facts: facts(["New keywords", pct(get(b, "organic_percentages.is_new"))], ["Moving up", pct(get(b, "organic_percentages.is_up"))], ["Moving down", pct(get(b, "organic_percentages.is_down"))]) }],
  "google-domain-ranked-keywords": (b) => tasks(b).map((x) => ({ title: s(get(x, "keyword_data.keyword")), url: link(get(x, "ranked_serp_element.serp_item.url")), stats: stats(["Position", get(x, "ranked_serp_element.serp_item.rank_group")], ["SV", get(x, "keyword_data.keyword_info.search_volume")], ["KD", get(x, "keyword_data.keyword_properties.keyword_difficulty")]), facts: facts(["Page", get(x, "ranked_serp_element.serp_item.url")]) })),
  "google-domain-competitors": (b) => arr(b, "").map((x) => ({ title: s(x.domain), url: link(x.domain), stats: stats(["Shared keywords", x.common_keywords], ["Their keywords", x.total_keywords], ["Ones you miss", x.missing_keywords], ["Traffic", x.traffic_sum]), facts: [] })),
  "google-domain-paid-keywords": (b) => arr(b, "results").map((x) => ({ title: s(x.keyword), stats: stats(["SV", x.searchVolume ?? x.search_volume], ["CPC", x.cpc != null ? `$${x.cpc}` : undefined]), facts: facts(["Ad", x.adTitle ?? x.title]) })),
  "web-backlinks-summary": (b) => arr(b, "results").map((x) => ({ title: s(x.root_domain ?? x.page), url: link(x.page), stats: stats(["Domain authority", x.domain_authority], ["Linking sites", x.root_domains_to_root_domain], ["Links", x.external_pages_to_root_domain], ["Spam score", x.spam_score]), facts: facts(["Page title", x.title], ["Last crawled", x.last_crawled]) })),
  "web-backlinks-list": (b) => arr(b, "backlinks").map((x) => ({ title: s(x.title) || s(x.url_from), by: s(x.url_from).replace(/^https?:\/\/(www\.)?/, "").split("/")[0], url: link(x.url_from), date: date(x.first_seen), stats: stats(["Site strength", x.domain_inlink_rank]), facts: facts(["Links to", x.url_to], ["Anchor", x.anchor], ["Nofollow", x.nofollow ? "Yes" : undefined]) })),
  "web-linking-domains-list": (b) => tasks(b).map((x) => ({ title: s(x.domain), url: link(x.domain), date: date(x.first_seen), stats: stats(["Rank", x.rank], ["Links", x.backlinks], ["Spam score", x.backlinks_spam_score]), facts: [] })),
  "web-backlinks-intersect": (b) => arr(b, "results").map((x) => ({ title: s(x.title) || s(x.page), url: link(x.page), stats: stats(["Domain authority", x.domain_authority], ["Spam score", x.spam_score]), facts: [] })),
  "web-anchors-list": (b) => arr(b, "anchors").map((x) => ({ title: s(x.anchor) || "(no words, an image or a bare link)", stats: stats(["Links", x.backlinks], ["Sites", x.refdomains]), facts: [] })),
  "web-url-metrics": (b) => arr(b, "pages").map((x) => ({ title: s(x.url), url: link(x.url), stats: stats(["Page strength", x.inlink_rank], ["Site strength", x.domain_inlink_rank]), facts: [] })),
  "web-site-top-pages": (b) => arr(b, "results").map((x) => ({ title: s(x.title) || s(x.page), url: link(x.page), stats: stats(["Page authority", x.page_authority], ["Linking sites", x.root_domains_to_page]), facts: facts(["Address", x.page]) })),
  "web-page-audit": (b) => { const it = tasks(b)[0] ?? {}; const errs = arr(it, "resource_errors.errors"); return [{ title: s(it.url) || "The page", url: link(it.url), stats: stats(["Score", it.onpage_score], ["Errors", errs.length], ["Warnings", arr(it, "resource_errors.warnings").length]), facts: facts(["Title", get(it, "meta.title")], ["Words", get(it, "meta.content.plain_text_word_count")]), text: errs.slice(0, 8).map((e) => `Line ${e.line}: ${s(e.message)}`).join("\n") }]; },
  "web-map": (b) => arr(b, "links").map((u) => ({ title: s(u).replace(/^https?:\/\/(www\.)?/, ""), url: link(u), stats: [], facts: [] })),
  "web-extract": (b) => arr(b, "results").map((x) => ({ title: s(x.title) || s(x.url), url: link(x.final_url ?? x.url), text: s(x.text), date: date(x.published_date), by: s(x.author), stats: [], facts: [] })),
  "web-screenshot": (b) => arr(b, "output.data.items").map((x) => ({ title: s(x.url), url: link(x.url), image: s(x.image) || undefined, stats: [], facts: [] })),
  "google-serp-ai-overview": (b, i) => { const d = get(b, "output.data") ?? {}; return d.answer || d.answerMarkdown ? [answer("Google AI Overview", s(d.answerMarkdown ?? d.answer), arr(d, "citations").map((c) => ({ title: s(c.title).replace(/\.? Opens in new tab\.?/, ""), url: s(c.url) })), s(d.prompt ?? i?.prompt))] : []; },
  "google-serp-ai-mode": (b) => (get(b, "answer.text") ? [answer("Google AI Mode", s(get(b, "answer.text")), [], s(b.query))] : []),
  "ai-search-chatgpt-scrape": (b, i) => { const r = b?.result ?? {}; return r.text || r.markdown ? [answer("ChatGPT", s(r.markdown ?? r.text), arr(r, "sources").map((x) => ({ title: s(x.label), url: s(x.url) })), s(i?.q ?? i?.prompt))] : []; },
  "ai-search-perplexity-answer": (b) => llm(b, "Perplexity"),
  "ai-search-gemini-answer": (b) => llm(b, "Gemini"),
  "ai-search-mentions-summary": (b) => tasks(b).map((x) => ({ title: "Mentions in AI answers", stats: stats(["Times named", get(x, "metrics.mentions")], ["How often asked", get(x, "metrics.ai_search_volume")]), facts: facts(["Assistant", platform(x.platform)]) })),
  "ai-search-mentions-top-brands": (b) => tasks(b).map((x) => ({ title: s(x.brand), stats: stats(["Times named", get(x, "metrics.mentions")], ["How often asked", get(x, "metrics.ai_search_volume")]), facts: facts(["Assistant", platform(x.platform)]) })),
  "ai-search-mentions-top-pages": (b) => tasks(b).map((x) => ({ title: s(x.page).replace(/^https?:\/\/(www\.)?/, ""), url: link(x.page), stats: stats(["Times cited", get(x, "metrics.mentions")], ["How often asked", get(x, "metrics.ai_search_volume")]), facts: facts(["Assistant", platform(x.platform)]) })),
  "ai-search-keywords-volume": (b) => tasks(b).map((x) => ({ title: s(x.keyword), stats: stats(["Asked in AI a month", x.ai_search_volume]), facts: [] })),
  "google-serp-videos": (b) => arr(b, "videos").map((x) => ({ title: s(x.title), by: [x.channel, x.source].filter(Boolean).join(" · "), url: link(x.link), image: s(x.imageUrl) || undefined, date: s(x.date) || undefined, text: s(x.snippet), stats: stats(["Length", x.duration]), facts: [] })),
  "google-serp-local": (b) => tasks(b).map((x) => ({ title: s(x.title), by: s(x.category), url: link(x.url), stats: stats(["Rating", get(x, "rating.value")], ["Reviews", get(x, "rating.votes_count")]), facts: facts(["Address", x.address]) })),
  "youtube-search-suggestions": (b) => arr(b, "data.suggestions").map((x) => ({ title: s(x), stats: [], facts: [] })),
  // Creatives
  "meta-ads-library-search": (b) => metaAds(b),
  "meta-ads-library-advertiser": (b) => metaAds(b),
  "linkedin-search-ads": (b) => arr(b, "ads").map((x) => ({ title: s(get(x, "commentary.text")).slice(0, 90) || "LinkedIn ad", by: s(get(x, "advertiser.name")), text: s(get(x, "commentary.text")), url: link(x.view_details_link), image: s(get(x, "advertiser.logo_url")) || undefined, stats: [], facts: facts(["Format", s(x.creative_type).replace(/_/g, " ").toLowerCase()]) })),
  "linkedin-ad-detail": (b) => arr(b, "element.variants").map((x) => ({ title: s(get(x, "content.headline")) || "LinkedIn ad", by: s(get(x, "advertiser.name")), text: s(get(x, "content.description")), url: link(get(x, "content.targetUrl")), image: s(get(x, "content.imageUrl") ?? get(x, "content.videoThumbnailUrl")) || undefined, stats: [], facts: facts(["Format", s(x.creativeType).replace(/_/g, " ").toLowerCase()], ["Button", get(x, "content.ctaLabel")]) })),
  "google-ads-transparency": (b) => arr(b, "ad_creatives").map((x) => ({ title: s(x.advertiser), url: link(x.details_link), image: s(x.image) || undefined, date: date(x.first_shown), stats: stats(["Days shown", x.total_days_shown]), facts: facts(["Format", x.format]) })),
  "tiktok-search-videos": (b) => arr(b, "data.search_item_list").map((x) => { const v = x.aweme_info ?? {}; return { title: s(v.desc) || "TikTok video", by: `@${s(get(v, "author.unique_id"))}`, url: link(v.share_url) ?? (get(v, "author.unique_id") ? `https://www.tiktok.com/@${get(v, "author.unique_id")}/video/${v.aweme_id}` : undefined), image: s(arr(v, "video.cover.url_list")[0]) || undefined, date: date(v.create_time), stats: stats(["Views", get(v, "statistics.play_count")], ["Likes", get(v, "statistics.digg_count")], ["Comments", get(v, "statistics.comment_count")]), facts: [] }; }),
  "tiktok-trends-hashtags": (b) => arr(b, "output.data.items").map((x) => ({ title: `#${s(x.hashtag)}`, stats: stats(["Rank", x.rank], ["Posts", x.posts], ["Views", x.views]), facts: [] })),
  "tiktok-trends-searches": (b) => arr(b, "data.trending_search_words").map((x) => ({ title: s(x.trendingSearchWord), stats: [], facts: [] })),
  "tiktok-video-comments": (b) => arr(b, "data.comments").map((x) => ({ title: s(x.text), by: s(get(x, "user.nickname")), stats: stats(["Likes", x.digg_count]), facts: [] })),
  "instagram-search-reels": (b) => arr(b, "output.data.reels").map((x) => ({ title: s(x.caption).split("\n")[0]!.slice(0, 100) || "Reel", by: `@${s(x.username)}`, text: s(x.caption), url: link(x.url), image: s(x.thumbnail) || undefined, date: date(x.createdUtc), stats: stats(["Views", x.views], ["Likes", x.likes], ["Comments", x.comments]), facts: facts(["Paid partnership", x.paidPartnership ? "Yes" : undefined]) })),
  "instagram-user-reels": (b) => arr(b, "rows").map((x) => ({ title: s(x.caption) || "Reel", url: link(x.url), image: s(x.thumbnail) || undefined, stats: stats(["Plays", x.plays], ["Likes", x.likes], ["Comments", x.comments]), facts: [] })),
  "youtube-search-videos": (b) => arr(b, "data.videos").map((x) => ({ title: s(x.title), by: s(x.author ?? x.channel_name), url: link(x.video_url ?? (x.video_id ? `https://www.youtube.com/watch?v=${x.video_id}` : "")), image: s(arr(x, "thumbnails")[0]?.url ?? x.thumbnail) || undefined, stats: stats(["Views", x.number_of_views ?? x.views], ["Length", x.video_length]), facts: facts(["Published", x.published_time]) })),
  "youtube-video-comments": (b) => arr(b, "rows").map((x) => ({ title: s(x.text), by: s(x.author), url: link(x.url), date: s(x.published) || undefined, stats: stats(["Likes", x.likes], ["Replies", x.replies]), facts: facts(["Pinned", x.pinned ? "Yes" : undefined], ["Hearted by the creator", x.hearted_by_creator ? "Yes" : undefined]) })),
  "ugc-clips-search": (b) => arr(b, "videos").map((x) => ({ title: s(x.title), by: s(x.model_name), text: s(x.description), url: link(x.preview_url), image: s(x.thumbnail_url) || undefined, stats: stats(["Seconds", x.duration_seconds], ["Price", x.price != null ? `$${x.price}` : undefined]), facts: facts(["Emotion", x.emotion], ["Setting", x.location], ["Age", x.age_range], ["Outfit", x.outfit]) })),
  "creators-search": (b) => arr(b, "results").map((x) => ({ title: s(x.title).split(" on ")[0] || s(x.title), text: s(x.title), url: link(x.url), stats: [], facts: [] })),
  "creators-profile": (b) => { const r = b?.result ?? {}; const ig = r.instagram ?? {}; return [{ title: s(ig.full_name ?? r.first_name ?? "Creator"), by: ig.username ? `@${ig.username}` : undefined, text: s(ig.biography), url: link(r.instagram_link ?? r.youtube_link), image: s(ig.profile_picture) || undefined, stats: stats(["Followers", ig.follower_count], ["Engagement", ig.engagement_percent != null ? `${ig.engagement_percent}%` : undefined], ["Avg likes", ig.avg_likes]), facts: facts(["Email", r.email], ["Location", r.location], ["Brand deals", r.has_brand_deals ? "Yes" : undefined]) }]; },
  "companies-brand-assets": (b) => [...arr(b, "brand.logos").map((x) => ({ title: `Logo · ${s(x.mode)}`, image: s(x.url) || undefined, url: link(x.url), stats: [], facts: facts(["Type", x.type]) })), ...arr(b, "brand.colors").map((x) => ({ title: s(x.hex), by: s(x.name), stats: [], facts: [] }))],
  "companies-brand-fonts": (b) => arr(b, "fonts").map((x) => ({ title: s(x.font), stats: stats(["Of the words", x.percent_words != null ? `${x.percent_words}%` : undefined]), facts: facts(["Used for", arr(x, "uses").slice(0, 6)], ["Fallbacks", arr(x, "fallbacks")]) })),
  "companies-brand-styleguide": (b) => { const g = b?.styleguide ?? {}; return [{ title: `${s(b?.domain)} style guide`, stats: [], facts: facts(["Accent", get(g, "colors.accent")], ["Background", get(g, "colors.background")], ["Text", get(g, "colors.text")], ["Heading font", get(g, "typography.headings.h1.fontFamily")], ["Body font", get(g, "typography.p.fontFamily")], ["Button", get(g, "components.button.primary.backgroundColor")]) }]; },
  "web-search-images": (b) => arr(b, "results").map((x) => ({ title: s(x.title), url: link(x.url), image: s(get(x, "thumbnail.src") ?? x.url) || undefined, stats: [], facts: [] })),
  // LinkedIn and social
  "linkedin-search-posts": (b) => arr(b, "elements").map((x) => ({ title: s(x.content).split("\n")[0]!.slice(0, 120), by: [get(x, "author.name"), get(x, "author.info")].filter(Boolean).join(" · "), text: s(x.content), url: link(x.linkedinUrl), date: date(get(x, "postedAt.date")), stats: stats(["Likes", get(x, "engagement.likes")], ["Comments", get(x, "engagement.comments")], ["Shares", get(x, "engagement.shares")]), facts: [] })),
  "linkedin-user-posts": (b) => arr(b, "posts").map((x) => ({ title: s(x.content).split("\n")[0]!.slice(0, 120), by: [get(x, "profile.name"), get(x, "profile.headline")].filter(Boolean).join(" · "), text: s(x.content), url: link(x.shareUrl), image: s(x.imageUrl) || undefined, date: date(x.date), stats: stats(["Reactions", x.reactionCount], ["Comments", x.commentCount], ["Reposts", x.sharesCount]), facts: facts(["Kind", x.postType]) })),
  "linkedin-company-posts": (b) => arr(b, "data.posts").concat(arr(b, "posts"), arr(b, "data.data")).map((x) => ({ title: s(x.text ?? x.content).split("\n")[0]!.slice(0, 120), text: s(x.text ?? x.content), url: link(x.url ?? x.post_url), date: date(x.posted_at ?? x.date), stats: stats(["Reactions", x.num_reactions ?? x.reactionCount], ["Comments", x.num_comments ?? x.commentCount]), facts: [] })),
  "x-search-posts": (b) => arr(b, "output.data.items").map((x) => ({ title: s(x.text).slice(0, 140), by: `${s(x.authorName)} @${s(x.authorUsername)}`, text: s(x.text), url: link(x.url), date: date(x.createdUtc), stats: stats(["Views", x.viewCount], ["Likes", x.likeCount], ["Replies", x.replyCount], ["Reposts", x.retweetCount]), facts: facts(["A reply", x.isReply ? "Yes" : undefined]) })),
  "x-user-posts": (b) => arr(b, "output.data.tweets").map((x) => ({ title: s(x.text).slice(0, 140), text: s(x.text), url: link(x.url), date: date(x.createdUtc), stats: stats(["Views", x.views], ["Likes", x.likes], ["Replies", x.replies], ["Reposts", x.retweets]), facts: facts(["A reply", x.isReply ? "Yes" : undefined]) })),
  "x-trending-topics": (b) => arr(b, "data.trends").map((x) => ({ title: s(x.name), by: s(x.context), stats: [], facts: [] })),
  // Reddit's search: posts sit in its page components (live test, 20 Nov).
  "reddit-search-posts": (b) => arr(b, "data.search.dynamic.components.main.edges").flatMap((e) => arr(e, "node.children")).map((c) => c?.post).filter(Boolean).map((x) => ({ title: s(x.postTitle ?? x.title), by: s(get(x, "subreddit.prefixedName")) || undefined, url: link(x.url ?? (x.permalink ? `https://www.reddit.com${x.permalink}` : "")), date: s(x.createdAt).slice(0, 10) || undefined, stats: stats(["Score", x.score], ["Comments", x.commentCount]), facts: [] })),
  "reddit-subreddit-posts": (b) => arr(b, "data.subredditV3.elements.edges").map((e) => { const x = e.node ?? {}; return { title: s(x.postTitle ?? x.title), by: s(get(x, "authorInfo.name")), url: link(x.permalink ? `https://www.reddit.com${x.permalink}` : x.url), stats: stats(["Score", x.score], ["Comments", x.commentCount]), facts: [] }; }),
  "hackernews-search-stories": (b) => arr(b, "rows").map((x) => ({ title: s(x.title), by: s(x.author), url: link(x.hn_url ?? x.url), date: date(x.created), text: s(x.text), stats: stats(["Points", x.points], ["Comments", x.comments]), facts: facts(["Links to", x.url]) })),
  "producthunt-launches-today": (b) => arr(b, "rows").map((x) => ({ title: s(x.name), by: s(x.topic), text: s(x.tagline), url: link(x.url), stats: stats(["Votes", x.votes]), facts: [] })),
  "medium-posts-list": (b) => arr(b, "rows").map((x) => ({ title: s(x.title), by: s(x.author), url: link(x.url ?? x.link), date: date(x.published ?? x.date), text: clean(x.summary), stats: [], facts: [] })),
  "substack-publication-posts": (b) => arr(b, "rows").map((x) => ({ title: s(x.title), by: s(x.author), text: s(x.subtitle), url: link(x.url), date: date(x.date), stats: stats(["Likes", x.likes], ["Comments", x.comments], ["Words", x.words]), facts: facts(["Paid subscribers only", x.paywalled ? "Yes" : undefined]) })),
  // PR & Media
  "web-search-news": (b) => arr(b, "results").map((x) => ({ title: s(x.title), by: s(x.publisher ?? x.site_name), url: link(x.url), date: s(x.date) || undefined, text: s(x.snippet), stats: [], facts: [] })),
  "google-serp-news": (b) => arr(b, "news_results").map((x) => ({ title: s(x.title), by: s(x.source), url: link(x.link), date: date(x.published_at) ?? s(x.date), text: s(x.snippet), stats: [], facts: [] })),
  "companies-news-feed": (b) => { const inc = arr(b, "included"); return arr(b, "data").map((x) => { const c = inc.find((i) => i.id === get(x, "relationships.company1.data.id"))?.attributes; return { title: s(get(x, "attributes.summary")), by: s(c?.company_name ?? c?.domain), date: date(get(x, "attributes.effective_date") ?? get(x, "attributes.found_at")), text: s(get(x, "attributes.article_sentence")), url: link(c?.domain), stats: [], facts: facts(["Kind", s(get(x, "attributes.category")).replace(/_/g, " ")], ["Event", get(x, "attributes.event")]) }; }); },
  "research-papers-search": (b) => arr(b, "results").map((x) => ({ title: s(x.title), by: arr(x, "authors").slice(0, 4).join(", ") || s(x.authors), url: link(x.url), date: date(x.publication_date) ?? s(x.year), text: s(x.content ?? x.abstract).slice(0, 1500), stats: stats(["Cited by", x.citation_count]), facts: [] })),
  "web-search-publications": (b) => arr(b, "results").map((x) => ({ title: s(x.title), by: arr(x, "authors").join(", "), url: link(x.url), date: s(x.year) || undefined, text: s(x.snippet), stats: stats(["Cited by", x.cited_by_count]), facts: facts(["Published in", x.venue], ["PDF", x.pdf_url]) })),
  "web-search-podcasts": (b) => arr(b, "results").map((x) => ({ title: s(x.title), url: link(x.url), image: s(x.image) || undefined, date: date(x.publishedDate), text: arr(x, "highlights").join(" … "), stats: [], facts: [] })),
  "spotify-search": (b) => arr(b, "shows.items").concat(arr(b, "podcasts")).map((x) => ({ title: s(x.name), by: s(x.publisher), url: link(get(x, "external_urls.spotify") ?? x.url), image: s(arr(x, "images")[0]?.url) || undefined, text: s(x.description), stats: stats(["Episodes", x.total_episodes]), facts: [] })),
  "spotify-podcast-episodes": (b) => arr(b, "episodes").concat(arr(b, "items")).map((x) => ({ title: s(x.name ?? x.title), url: link(get(x, "external_urls.spotify") ?? x.url), date: date(x.release_date), text: s(x.description), stats: stats(["Minutes", x.duration_ms ? Math.round(x.duration_ms / 60000) : undefined]), facts: [] })),
  "web-answer": (b, i) => (b?.answer ? [answer("Answer", s(b.answer), arr(b, "citations").map((c) => ({ title: s(c.title), url: s(c.url) })), s(i?.query))] : []),
  "glassdoor-company-reviews": (b) => arr(b, "rows").map((x) => ({ title: s(x.title), by: s(x.job_title), url: link(x.url), date: date(x.date), text: [x.pros && `Pros: ${s(x.pros)}`, x.cons && `Cons: ${s(x.cons)}`, x.advice && `Advice: ${s(x.advice)}`].filter(Boolean).join("\n\n"), stats: stats(["Rating", x.rating]), facts: facts(["Recommends", x.recommends === true ? "Yes" : x.recommends === false ? "No" : undefined], ["Still there", x.current ? "Yes" : undefined]) })),
  "web-feed-read": (b) => arr(b, "rows").map((x) => ({ title: s(x.title), by: s(x.author), url: link(x.link ?? x.id), date: date(x.published), text: clean(x.summary), stats: [], facts: [] })),
  "web-search": (b) => arr(b, "results").map((x) => ({ title: s(x.title), by: s(x.site_name), url: link(x.url), text: s(x.snippet), stats: [], facts: [] })),
};
function platform(p: unknown) { return ({ chat_gpt: "ChatGPT", google: "Google AI", perplexity: "Perplexity", gemini: "Gemini" } as Record<string, string>)[s(p)] ?? s(p); }
function llm(b: any, name: string): View[] {
  const r = arr(b, "tasks.0.result")[0]; if (!r) return [];
  const sec = arr(r, "items").flatMap((it) => arr(it, "sections"));
  const text = sec.map((x) => s(x.text)).join("\n\n");
  const src = sec.flatMap((x) => arr(x, "annotations")).map((a) => ({ title: s(a.title), url: s(a.url) })).filter((a) => a.url);
  const asked = s(get(b, "tasks.0.data.user_prompt") ?? arr(b, "tasks.0.data.message_chain").slice(-1)[0]?.message);
  return text ? [answer(name, text, src.filter((x, i, a) => a.findIndex((y) => y.url === x.url) === i), asked)] : [];
}
function metaAds(b: any): View[] {
  return arr(b, "rows").map((x) => ({ title: s(x.title) || s(x.body).slice(0, 90) || "Ad", by: s(x.page_name), text: s(x.body), url: link(x.ad_url), image: s(arr(x, "images")[0] ?? arr(x, "cards")[0]?.image) || undefined, date: date(x.start_date),
    stats: stats(["Cards", arr(x, "cards").length || undefined]), facts: facts(["Button", x.cta], ["Landing page", x.link_url], ["Where", arr(x, "platforms")], ["Still running", x.is_active ? "Yes" : x.is_active === false ? "No" : undefined]) }));
}

/** Does this tool have a reader for its real response? */
export const reads = (toolId: string) => !!READ[toolId];
/** A real response as rows. Tools without a reader return null (the caller falls back to plain rows). */
/** The tool's own reader only (null when it has none). */
export function readOwn(toolId: string, body: unknown, input?: Record<string, unknown>): View[] | null {
  const r = READ[toolId]; if (!r) return null;
  try { return r(body, input).filter((v) => v.title && !/\bundefined\b|\[object /.test(v.title)).map(unbrand); } catch { return []; }
}
/** treg's standard shapes, read for the screen (no tool-specific reader needed). */
export const readStandard = (body: unknown): View[] => fromStandard(body).filter((v) => v.title && !/\bundefined\b|\[object /.test(v.title)).map(unbrand);
export function readRows(toolId: string, body: unknown, input?: Record<string, unknown>): View[] | null {
  const own = readOwn(toolId, body, input);
  if (own?.length) return own;
  // Routed tools answer in treg's standard shapes ({companies}, {jobs}, {people}, {posts}, …), whichever provider served
  // them (live test 20 Nov: 30 of 40 routed tools read nothing with their provider-shaped reader). One reader for those.
  const std = fromStandard(body).filter((v) => v.title && !/\bundefined\b|\[object /.test(v.title)).map(unbrand);
  return std.length ? std : own;
}

// ---- treg's standard shapes (routed tools) ---------------------------------------------------------------------------
const LISTS = ["companies", "jobs", "people", "articles", "places", "results", "rows", "keywords", "backlinks", "anchors", "pages", "sources", "ads", "videos", "comments", "reels", "posts", "series"];
const first = (o: any, ps: string[]) => { for (const p of ps) { const v = get(o, p); if (v !== undefined && v !== null && s(v) !== "" && typeof v !== "object") return v; } return undefined; };
/** One item, whatever it is: a title, who or where it's from, a link, a date, the numbers that matter, the rest as facts. */
function stdItem(x0: any): View {
  let x = x0?.node ?? x0?.aweme_info ?? x0;   // Reddit's feed edges, TikTok's search wrappers
  // Reddit's feed cells: the title cell, the author line; the post's address from its id (t3_<id>).
  if (Array.isArray(x?.cells)) { const c = Object.assign({}, ...x.cells); x = { title: get(c, "titleCell.title"), author: c.authorName, date: c.createdAt, url: x.groupId?.startsWith("t3_") ? `https://www.reddit.com/comments/${x.groupId.slice(3)}` : undefined }; }
  const name = first(x, ["full_name", "name", "title", "attributes.title", "postTitle", "headline", "keyword", "value", "anchor", "caption", "desc", "content", "text", "body", "snippet", "label", "date", "email", "phone"])
    ?? [x.first_name, x.last_name].filter(Boolean).join(" ");
  const by = first(x, ["company", "company_name", "relationships.company.data.attributes.company_name", "author.nickname", "author.displayName", "author.name", "authorName", "authorHandle", "author", "displayName", "username", "channel", "publisher", "site_name", "domain", "page_name", "username", "ownerUsername", "industry", "industries", "location"]);
  // Nothing to call it (a reel with no caption, a cited source with no label): its address.
  const title = (s(name) || s(first(x, ["url", "link"])).replace(/^https?:\/\/(www\.)?/, "")).split("\n")[0]!.slice(0, 160);
  const text = s(first(x, ["about", "summary", "description", "snippet", "content", "text", "body", "desc"]) ?? "");
  return {
    title, by: s(by) && s(by) !== title ? s(by) : undefined,
    url: link(first(x, ["url", "link", "ad_url", "post_url", "linkedin_url", "profile_url", "website_url", "website", "permalink", "url_from", "pdf_url", "attributes.url", "share_url"])),
    image: link(first(x, ["thumbnail", "image", "avatarUrl", "logo"])),
    date: s(first(x, ["date", "published", "published_at", "publishedTime", "createdUtc", "create_time", "first_seen", "attributes.first_seen_at"])) || undefined,
    text: text && text !== title ? text.slice(0, 600) : undefined,
    stats: stats(["Searches", x.volume ?? x.search_volume], ["Difficulty", x.difficulty], ["CPC", x.cpc], ["Views", x.number_of_views ?? x.plays ?? x.views ?? get(x, "statistics.play_count")],
      ["Likes", x.likes ?? x.likeCount ?? x.digg_count ?? x.reactionCount ?? get(x, "engagement.likes") ?? get(x, "statistics.digg_count")], ["Comments", x.comments ?? x.replyCount ?? get(x, "statistics.comment_count")],
      ["Position", x.position ?? x.rank_group], ["Employees", x.employees], ["Rating", get(x, "rating.value") ?? x.rating], ["Backlinks", typeof x.backlinks === "number" ? x.backlinks : undefined], ["Cited by", x.cited_by_count]).slice(0, 4),
    facts: [],
  };
}
export function fromStandard(body: unknown): View[] {
  const o: any = body; if (!o || typeof o !== "object") return [];
  // An AI's answer (routed ChatGPT and the like): the answer itself, the brands it names and the pages it cites.
  if (typeof o.answer === "string" && o.answer.trim()) return [answer("The answer", o.answer, (Array.isArray(o.sources) ? o.sources : []).map((x: any) => ({ title: s(x.label ?? x.title) || s(x.url).replace(/^https?:\/\/(www\.)?/, ""), url: s(x.url) })).filter((x: { url: string }) => x.url))];
  for (const k of LISTS) if (Array.isArray(o[k]) && o[k].length && typeof o[k][0] === "object") return o[k].map(stdItem);
  if (Array.isArray(o.keywords) && o.keywords.length) return o.keywords.map((k: any) => stdItem(typeof k === "string" ? { value: k } : k));
  // One record (an enriched company or person, an email, a phone, a page's numbers).
  const one = o.metrics && typeof o.metrics === "object" ? { ...o.metrics, title: o.url ?? "Page metrics" } : o.summary && typeof o.summary === "object" ? { ...o.summary, title: "Backlinks" } : o;
  const v = stdItem(one);
  if (!v.title) return [];
  v.facts = Object.entries(one).filter(([, x]) => x !== null && x !== "" && typeof x !== "object").slice(0, 10).map(([k, x]) => [k.replace(/_/g, " "), s(x)]);
  return [v];
}

/** Customers never see who supplies the data: links to a data supplier's own site are dropped (pictures stay; their
 *  address isn't shown). The list is the suppliers' web addresses. */
const SUPPLIER_HOSTS = /(^|\.)(exa\.ai|brand\.dev|hunter\.io|apify\.com|hirebase\.org|tikhub\.io|serpapi\.com|dataforseo\.com|dansugcmodels\.com|crawl4ai\.com|scrapecreators\.com|predictleads\.com|theirstack\.com|aviato\.co|moz\.com\/api|openmart\.ai|fetchin\.io|harvestapi\.ai|influencers\.club|blitzapi\.ai|leadmagic\.io|icypeas\.com|tomba\.io|valyu\.network|bravesearch\.com|seranking\.com\/api|spyfu\.com\/api|justoneapi\.com|adyntel\.com|jobspipe\.com|companyenrich\.com|moltsets\.com|aiark\.com|thecompaniesapi\.com|fundable\.com|anyapi\.io|treg\.dev|tinyfish\.ai)$/i;
const supplierLink = (u?: string) => { if (!u) return false; try { const h = new URL(u).hostname.replace(/^www\./, ""); return SUPPLIER_HOSTS.test(h) || SUPPLIER_HOSTS.test(h + new URL(u).pathname); } catch { return false; } };
function unbrand(v: View): View {
  return { ...v, url: supplierLink(v.url) ? undefined : v.url, facts: v.facts.filter(([, x]) => !supplierLink(x)), sources: v.sources?.filter((x) => !supplierLink(x.url)) };
}

const EX = EXAMPLES as Record<string, { asked: string | null; body: unknown }>;
/** Catalog examples that hide the real thing (redacted, placeholder or cut short) aren't shown as samples. */
const PLACEHOLDER = /synthetic example|redacted|nested object truncated|^example (company|person|founder|coffee|image)$|^alex example$|^a company$|^tiktok video$|example\.(com|invalid)/i;
/** A sample that names one of our data suppliers (its own site as the example, e.g. a backlink check on moz.com) isn't
 *  shown: customers never see who supplies the data. The names are the catalog's supplier prefixes. */
export const SUPPLIER_WORDS = /\b(adyntel|aiark|anyapi|aviato|blitz ?api|brand\.?dev|brave ?search|companyenrich|crawl4ai|dansugc|dataforseo|exa\.ai|fetchin|fundable|harvest ?api|hunter\.io|icypeas|influencers ?club|jobspipe|justoneapi|lead ?magic|moltsets|moz|openmart|predict ?leads|scrape ?creators|se ?ranking|serp ?api|serper|spyfu|the ?companies ?api|their ?stack|tikhub|tomba|valyu|treg|contactout|tinyfish)\b/i;
const visible = (v: View) => JSON.stringify([v.title, v.by, v.text, v.facts, v.stats, v.sources?.map((x) => x.title), v.brands]);
const usable = (v: View) => ![v.title, v.by ?? "", v.url ?? ""].some((x) => PLACEHOLDER.test(x)) && !SUPPLIER_WORDS.test(visible(v));
/** The sample for a tool: the catalog's real example response, read like a live one, and what it was asked. */
export function sample(toolId: string): { rows: View[]; asked: string | null } | null {
  const e = EX[toolId]; if (!e || !READ[toolId]) return null;
  const rows = (readRows(toolId, e.body) ?? []).filter(usable);
  if (!rows.length) return null;
  // An AI answer says what it was asked; ids and test words aren't worth showing.
  const fromAnswer = rows[0]!.by?.startsWith("Asked: ") ? rows[0]!.by.slice(7) : null;
  const asked = fromAnswer ?? (e.asked && !/^\d+$/.test(e.asked) && !/nonexistent|example\./i.test(e.asked) && !SUPPLIER_WORDS.test(e.asked) ? e.asked : null);
  return { rows, asked };
}

/** Made-up rows (things.ts) as readable rows, for tools whose catalog example can't be shown. */
export function fromFlat(r: Record<string, unknown>, names: Record<string, string>): View {
  const keys = Object.keys(r); const t = keys[0] ?? "";
  const isUrl = (v: unknown) => /^https?:\/\//.test(String(v ?? ""));
  return { title: s(r[t]), url: keys.map((k) => r[k]).find(isUrl) as string | undefined, text: typeof r.text === "string" && t !== "text" ? r.text : typeof r.said === "string" ? r.said : undefined,
    stats: keys.slice(1).filter((k) => typeof r[k] === "number").map((k) => [names[k] ?? k, num(r[k])] as [string, string]),
    facts: keys.slice(1).filter((k) => typeof r[k] === "string" && r[k] !== "" && !isUrl(r[k]) && k !== "text" && k !== "said").map((k) => [names[k] ?? k, s(r[k])] as [string, string]) };
}

/** A row as plain columns (CSV, Open as a table). */
export function flatRow(v: View): Record<string, string> {
  return { Title: v.title, ...(v.by ? { From: v.by } : {}), ...(v.date ? { Date: v.date } : {}), ...Object.fromEntries(v.stats), ...Object.fromEntries(v.facts), ...(v.brands?.length ? { "Brands named": v.brands.join(", ") } : {}), ...(v.text ? { Text: v.text.slice(0, 2000) } : {}), ...(v.url ? { Link: v.url } : {}) };
}
