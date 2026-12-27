const { TEMPLATES } = await import(process.cwd() + "/pipeline/plays/templates.ts");
const answersFor = (t: any, pick: number) => {
  const a: Record<string, any> = { offer: pick ? "" : "contract software for legal teams" };
  for (const q of t.questions) {
    if (q.field === "employees") { const r = [[11, 50], [51, 200], [11, 200], [201, 1000]][pick % 4]; a.employees_min = r[0]; a.employees_max = pick === 3 ? 100000 : r[1]; continue; }
    if (q.free || !q.options.length) { a[q.field] = q.field === "accounts" ? (pick ? "https://linkedin.com/in/a, https://linkedin.com/company/b" : ["https://x.com/alpha", "https://x.com/beta", "https://x.com/gamma"]) : `${q.field} answer ${pick}`; continue; }
    const o = q.options[pick % q.options.length];
    a[q.field] = q.multi ? q.options.slice(pick % q.options.length, (pick % q.options.length) + 2) : (["countries", "personas", "roles"].includes(q.field) ? [o] : o);
  }
  if (pick === 2) a.exclusions = ["Agencies", "Competitors"];
  if (pick === 1) a.signals = ["paid social"];
  return a;
};
const out = TEMPLATES.map((t: any) => ({
  key: t.key, name: t.name, job: t.job, description: t.description, trigger: t.trigger, entity: t.entity, needs: t.needs ?? null, hidden: !!t.hidden, questions: t.questions,
  cases: [0, 1, 2, 3].map((p) => { const answers = answersFor(t, p); let spec = null, summary = null, error = null; try { spec = t.build(answers); summary = t.summary(answers); } catch (e: any) { error = String(e?.message ?? e); } return { answers, spec, summary, error }; }),
}));
process.stdout.write(JSON.stringify(out, null, 1));
