export default async function (api) {
  const company = await api.call('GET', '/api/access/companies', { expect: 200 });
  const workspace = company.json.current;
  // Signup website read: no data gateway is configured, so a normal start is unavailable.
  const read = await api.call('POST', '/api/site/read', { body: { url: 'https://example.com', workspace, market: 'United States' }, expect: 503 });
  if (read.json?.id) await api.call('GET', '/api/site/read', { query: { id: read.json.id }, expect: 200 });
  await api.call('POST', '/api/site/read', { body: { url: '' }, expect: 400 });
  await api.call('GET', '/api/site/read', { query: { id: 'sr_missing000000' }, expect: 404 });
  api.note('/api/site/read', 'A normal website read returns 503 before creating a job because dataConnected is false; missing-job GET is recorded.');
  // Home change inbox and Brand's reread action; no saved pages means no external fetch.
  await api.call('GET', '/api/site/changes', { query: { workspace }, expect: 200 });
  await api.call('POST', '/api/site/changes', { body: { workspace, ids: [] }, expect: 200 });
  await api.call('POST', '/api/site/changes', { body: {}, expect: 400 });
  await api.call('POST', '/api/site/reread', { body: { workspace: `acme:${Date.now()}`, domain: 'example.com' }, expect: 200 });
  await api.call('POST', '/api/site/reread', { body: {}, expect: 400 });
  await api.call('GET', '/api/site/style', { expect: 400 });
  api.note('/api/site/style', 'Normal style reads fetch the public website and CSS directly even in mock mode; omitted to keep requests on this machine.');
}
