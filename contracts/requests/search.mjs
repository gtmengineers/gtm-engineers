export default async function (api) {
  // Search home, saved research and the Tools starter chips.
  for (const route of ['audit', 'tracking', 'ai-visibility', 'ask', 'competitors']) {
    await api.call('GET', `/api/search/${route}`, { expect: 200 });
  }
  for (const kind of ['keywords', 'prompts']) await api.call('GET', '/api/search/suggest', { query: { for: kind }, expect: 200 });
  await api.call('POST', '/api/search/suggest', { body: {}, expect: [200, 400] }); // Empty Brand has no offerings; populated Brand starts a local AI job.
  const state = await api.call('GET', '/api/state', { query: { key: 'search' }, expect: 200 });
  if (!state.json?.doc?.context?.site || !state.json?.doc?.prompts?.length) {
    await api.call('POST', '/api/search/ai-visibility', { expect: 400 });
  } else api.note('/api/search/ai-visibility', 'Run now with a configured plan queries external AI visibility providers; only GET is called.');
  await api.call('POST', '/api/search/ask', { body: {}, expect: 400 });
  await api.call('POST', '/api/search/ask', { body: { message: 'What should Acme Test improve first?' }, expect: 200 });
  if (!state.json?.doc?.context?.site) {
    // With no site, the worker exits before reaching outside research providers.
    await api.call('POST', '/api/search/competitors', { body: { domains: ['example.com'], markets: ['United States'] }, expect: 200 });
  } else api.note('/api/search/competitors', 'Normal POST with a configured site calls outside data services; only GET is called.');

  // Account-backed performance: valid requests stop at the local missing-connection gate.
  await api.call('GET', '/api/search/performance', { query: { domain: 'example.com', range: '28d' }, expect: 502 });
  await api.call('GET', '/api/search/performance', { expect: 400 });
  await api.call('GET', '/api/search/bing', { query: { domain: 'example.com', range: '28d' }, expect: 409 });
  await api.call('GET', '/api/search/bing', { expect: 400 });

  // Tools validate first; the data gateway gate then returns 503 without buying data.
  const market = { country: 'United States', language: 'English' };
  for (const [route, body] of [
    ['keywords', { seed: 'Acme Test workflow', market }],
    ['serp', { keyword: 'Acme Test workflow', site: 'example.com', market }],
    ['page-check', { url: 'https://example.com/guide', keyword: 'Acme Test workflow', site: 'example.com', market }],
  ]) {
    await api.call('POST', `/api/search/${route}`, { body, expect: 503 });
    await api.call('POST', `/api/search/${route}`, { body: {}, expect: 400 });
  }

  // Start a writing job, poll its generated id, and list the Tools history.
  const job = await api.call('POST', '/api/search/jobs', { body: {
    kind: 'outline', ref: `acme-${Date.now()}`, input: { keyword: 'Acme Test workflow', title: 'A workflow guide', site: 'example.com', market },
  }, expect: 200 });
  if (job.json?.id) await api.call('GET', '/api/search/jobs', { query: { ids: job.json.id }, expect: 200 });
  await api.call('GET', '/api/search/jobs', { query: { kind: 'keywords' }, expect: 200 });
  await api.call('GET', '/api/search/jobs', { query: { kind: 'unknown' }, expect: 400 });
  await api.call('POST', '/api/search/jobs', { body: {}, expect: 400 });

  // Pasted tables are parsed locally and need no AI.
  await api.call('POST', '/api/search/plan-import', { body: { text: 'Keyword,Title\nAcme Test workflow,How Acme Test plans work\nAcme Test guide,A planning guide' }, expect: 200 });
  await api.call('POST', '/api/search/plan-import', { body: {}, expect: 400 });
  const paper = await api.call('POST', '/api/search/white-paper', { body: {
    title: `Acme Test ${Date.now()}`, text: '# Acme Test planning\n\n## Plan clearly\n\n' + 'Acme Test is a fictional company. This synthetic guide explains how a team can plan work, review progress, and learn from results. '.repeat(5),
  }, expect: 200 });
  await api.call('POST', '/api/search/white-paper', { body: {}, expect: 400 });

  // Cached readiness does not fetch websites. Normal scans and drafts fetch public files directly.
  await api.call('GET', '/api/search/readiness', { query: { domain: 'example.com', cached: '1' }, expect: 200 });
  await api.call('GET', '/api/search/readiness', { expect: 400 });
  await api.call('POST', '/api/search/readiness', { body: {}, expect: 400 });
  api.note('/api/search/readiness', 'Uncached scans and fix drafts fetch public websites directly even in mock mode; cached read and validation are called.');

  // Publish pickers and validation, with no GitHub/Webflow account or remote write.
  await api.call('GET', '/api/search/publish/github', { expect: 409 });
  await api.call('GET', '/api/search/publish/github', { query: { repo: 'bad repo' }, expect: 400 });
  await api.call('GET', '/api/search/publish/detect', { query: { kind: 'github' }, expect: 200 });
  await api.call('GET', '/api/search/publish/detect', { expect: 400 });
  await api.call('POST', '/api/search/publish/detect', { body: { kind: 'github', domain: 'example.com' }, expect: 409 });
  await api.call('POST', '/api/search/publish/detect', { body: {}, expect: 400 });
  await api.call('PATCH', '/api/search/publish/detect', { body: { merger: 'reviewer@example.com' }, expect: 409 });
  await api.call('PATCH', '/api/search/publish/detect', { body: { merger: {} }, expect: 400 });
  await api.call('POST', '/api/search/publish', { body: {}, expect: 400 });
  api.note('/api/search/publish', 'A valid publish creates a GitHub pull request or a live Webflow item; only local validation is called.');

  // Remove only the drafts created by the white-paper conversion.
  if (paper.json?.pageId) await api.call('DELETE', `/api/abm/lp/pages/${paper.json.pageId}`, { expect: 200 });
  if (paper.json?.ebookId) await api.call('DELETE', `/api/abm/lp/ebooks/${paper.json.ebookId}`, { expect: 200 });
}
