export default async function (api) {
  // Connections status and Post as: no LinkedIn author is connected locally.
  await api.call('GET', '/api/connections', { expect: 200 });
  await api.call('POST', '/api/connections', { body: { tool: 'linkedin', postAs: 'urn:li:person:acme-test' }, expect: 409 });
  await api.call('POST', '/api/connections', { body: {}, expect: 400 });

  // Tool connect/disconnect validation. Valid connect actions would call Nango.
  for (const path of ['/api/connections/connect', '/api/connections/disconnect', '/api/connections/nango']) {
    await api.call('POST', path, { body: {}, expect: 400 });
    api.note(path, 'Successful action requires an external Nango connection; no provider session is created or removed.');
  }
  api.note('/api/connections/nango/webhook', 'Provider webhook requires a real Nango HMAC signature.');
  await api.call('GET', '/api/connections/crm', { expect: 200 });
  await api.call('POST', '/api/connections/crm', { body: { source: 'hubspot', action: 'pause' }, expect: 409 });
  await api.call('POST', '/api/connections/crm', { body: {}, expect: 400 });
  api.note('/api/connections/crm', 'Connect/resume/disconnect success requires Nango and a connected CRM.');

  // Search Console picker: automatic works locally; reading properties has no Nango.
  await api.call('GET', '/api/connections/search-console', { query: { domain: 'example.com' }, expect: 502 });
  await api.call('POST', '/api/connections/search-console', { body: { site: null }, expect: 200 });
  await api.call('POST', '/api/connections/search-console', { body: { site: 'bad-property' }, expect: 400 });

  // Bing: do not submit a key (connectBing verifies it over the network).
  await api.call('GET', '/api/connections/bing', { query: { domain: 'example.com' }, expect: 200 });
  await api.call('POST', '/api/connections/bing', { body: {}, expect: 400 });
  await api.call('POST', '/api/connections/bing', { body: { site: null }, expect: 409 });
  await api.call('POST', '/api/connections/bing', { body: { disconnect: true }, expect: 200 });
  api.note('/api/connections/bing', 'Connecting a key verifies it with Bing; no keys or external requests are submitted.');

  // Google consent redirects are recorded without following them; callback has no state cookie.
  await api.call('GET', '/api/connections/google-ads/start', { expect: 303 });
  await api.call('GET', '/api/connections/google-ads/callback', { expect: 303 });
  await api.call('GET', '/api/connections/google-ads', { expect: 200 });
  await api.call('POST', '/api/connections/google-ads', { body: {}, expect: 400 });
  await api.call('POST', '/api/connections/google-ads', { body: { disconnect: true }, expect: 200 });

  // Teammate connect links are local records; revoke before testing a public link.
  const person = `acme-${Date.now()}`;
  const invite = await api.call('POST', '/api/connections/linkedin/people', { body: { action: 'invite', person, name: 'Acme Test Teammate' }, expect: 200 });
  await api.call('GET', '/api/connections/linkedin/people', { expect: 200 });
  await api.call('POST', '/api/connections/linkedin/people', { body: {}, expect: 400 });
  if (invite.json?.id) await api.call('POST', '/api/connections/linkedin/people', { body: { action: 'revoke', id: invite.json.id }, expect: 200 });
  await api.call('POST', '/api/connections/linkedin/people', { body: { action: 'remove', person }, expect: 200 });
}
