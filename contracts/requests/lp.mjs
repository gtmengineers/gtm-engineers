export default async function (api) {
  // Publish a synthetic page so beacons exercise a real snapshot, as the inline script does.
  const stamp = Date.now();
  const created = await api.call('POST', '/api/abm/lp/pages', { body: { from: 'template', template: 'demo', name: `Acme Test beacon ${stamp}` } });
  const page = created.json.page;
  await api.call('POST', `/api/abm/lp/pages/${page.id}/publish`, { body: { live: true } });
  const publicPage = await api.call('GET', `/lp/${page.id}`);
  const headers = { origin: 'https://example.com', 'content-type': 'text/plain', 'user-agent': 'Mozilla/5.0 Contract Browser' };

  // beacon: view and hide-time depth; malformed payloads are deliberately ignored with 204.
  await api.call('OPTIONS', '/api/lp/beacon', { headers, expect: 204 });
  await api.call('POST', '/api/lp/beacon', { headers, body: { p: page.id, v: 'base', id: `test-${stamp}`, k: 'v' }, expect: 204 });
  const sections = page.sections.slice(0, 2).map(s => s.id);
  await api.call('POST', '/api/lp/beacon', { headers, body: { p: page.id, v: 'base', id: `test-${stamp}`, k: 'd', s: sections, f: sections.at(-1), b: 1 }, expect: 204 });
  await api.call('POST', '/api/lp/beacon', { headers, body: '{', expect: 204 });

  // who: missing recognition data returns {} without identifying a public IP.
  await api.call('OPTIONS', '/api/lp/who', { headers, expect: 204 });
  await api.call('GET', '/api/lp/who', { headers, query: { p: page.id }, expect: 200 });
  await api.call('GET', '/api/lp/who', { headers, query: { p: 'contract-missing' }, expect: 200 });

  // share: published hash-addressed preview image and unknown/invalid filenames.
  const imageUrl = publicPage.text.match(/https?:[^"<>\s]*\/api\/lp\/share\/[^"<>\s]+/);
  if (imageUrl) await api.call('GET', new URL(imageUrl[0].replaceAll('&amp;', '&')).pathname, { expect: 200 });
  else api.note('/api/lp/share/[co]/[file]', 'next start sets NODE_ENV=production: storageReady() disables local files without R2, so publishing omits the unavailable share image. Missing files recorded below.');
  await api.call('GET', '/api/lp/share/contract-missing/a-12345678.png', { expect: 404 });
  await api.call('GET', '/api/lp/share/contract-missing/invalid.png', { expect: 404 });
  await api.call('POST', `/api/abm/lp/pages/${page.id}/publish`, { body: { live: false } });
  await api.call('DELETE', `/api/abm/lp/pages/${page.id}`);
}
