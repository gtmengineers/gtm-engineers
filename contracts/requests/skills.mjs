// Team skill editor, versions, then archive.
export default async function (api) {
  const slug = `acme-contract-${Date.now()}`;
  const markdown = `---\nname: ${slug}\ndescription: Review synthetic Acme Test company records for a local contract test.\n---\n\nRead the local tables and summarize the made-up Acme Test records. Ask before sending anything.\n`;
  await api.call("GET", "/api/skills", { expect: 200 });
  await api.call("POST", "/api/skills", { body: { action: "save", markdown }, expect: 200 });
  await api.call("GET", "/api/skills", { query: { slug }, expect: 200 });
  await api.call("POST", "/api/skills", { body: { action: "save", markdown: markdown + "Review the company names too.\n" }, expect: 200 });
  await api.call("POST", "/api/skills", { body: { action: "save", markdown: "invalid" }, expect: 400 });
  await api.call("POST", "/api/skills", { body: { action: "archive", slug }, expect: 200 });
  await api.call("GET", "/api/skills", { query: { slug }, expect: 404 });
}
