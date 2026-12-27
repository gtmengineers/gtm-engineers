export default async function (api) {
  const stamp = Date.now();
  // Local signout and auth returns never contact Supabase (not configured).
  await api.call('GET', '/signout', { expect: 303 });
  await api.call('POST', '/signout', { expect: 303 });
  await api.call('GET', '/auth/callback', { expect: 307 });
  await api.call('GET', '/auth/callback', { query: { next: '/abm', verified: 1 }, expect: 307 });

  // Invite peek and redirect with missing or well-formed unknown tokens.
  await api.call('GET', '/join/accept', { query: { peek: 1 }, expect: 200 });
  await api.call('GET', '/join/accept', { expect: 307 });
  await api.call('GET', '/join/accept', { query: { t: 'contract_missing_invite_123456', peek: 1 }, expect: 200 });
  await api.call('GET', '/join/accept', { query: { t: 'contract_missing_invite_123456' }, expect: 307 });

  // Hosted page: create and publish through the same API the page editor uses.
  const made = await api.call('POST', '/api/abm/lp/pages', { body: { from: 'template', template: 'demo', name: `Acme Test public page ${stamp}` } });
  const page = made.json.page;
  const ebook = (await api.call('POST', '/api/abm/lp/ebooks', { body: { title: `Acme Test public guide ${stamp}`, blocks: [] } })).json.ebook;
  await api.call('PATCH', `/api/abm/lp/pages/${page.id}`, { body: { sections: [...page.sections, { id: 'testasset', kind: 'asset', f: { title: 'Acme Test guide', asset: ebook.id, edition_id: 'base', fields: 'Email', button: 'Read guide' } }] } });
  await api.call('POST', `/api/abm/lp/pages/${page.id}/publish`, { body: { live: true } });
  await api.call('GET', `/lp/${page.id}`, { expect: 200 });
  await api.call('GET', `/lp/${page.id}`, { query: { utm_source: 'contract', utm_campaign: 'acme-test' }, expect: 200 });
  await api.call('POST', `/lp/${page.id}`, { form: { name: 'Acme Test Visitor', email: `visitor-${stamp}@example.com`, company: 'Acme Test' }, expect: 303 });
  await api.call('POST', `/lp/${page.id}`, { form: { email: 'invalid' }, expect: 303 }); // Form errors are swallowed; still redirects.
  await api.call('GET', '/lp/contract-missing', { expect: 404 });
  await api.call('POST', '/lp/contract-missing', { form: { email: 'visitor@example.com' }, expect: 404 });

  // Host routes require a verified domain, which API creation cannot activate without external DNS.
  for (const path of ['/lp-host/contract-missing', '/lp-site/missing.example.com/contract-missing']) {
    await api.call('GET', path, { expect: 404 });
    await api.call('POST', path, { form: { email: 'visitor@example.com' }, expect: 404 });
  }
  for (const path of ['/lp-host/robots.txt', '/lp-host/sitemap.xml', '/lp-site/missing.example.com/sitemap.xml', '/lp-site/missing.example.com/_lp/ping']) await api.call('GET', path, { expect: 404 });

  // Published ebook links are handed out by the page's post-form state, never fabricated.
  const sentPage = await api.call('GET', `/lp/${page.id}?sent=1`, { expect: 200 });
  const readerMatch = sentPage.text.match(/(?:https?:[^"<>\s]*)?\/a\/[A-Za-z0-9_-]+\/base\?t=[A-Za-z0-9_-]+/);
  if (!readerMatch) throw new Error('Published ebook reader link was missing');
  const reader = new URL(readerMatch[0], 'http://127.0.0.1:3600');
  const readerPath = reader.pathname + reader.search;
  await api.call('GET', readerPath, { expect: 200 });
  await api.call('GET', readerPath + '&pdf=1', { expect: 404 }); // Production disables local PDF storage without R2.
  await api.call('GET', reader.pathname, { expect: 404 }); // Signature required.
  // Unknown IDs and host aliases also exercise the public ebook dispatchers.

  await api.call('GET', '/a/contract-missing/base', { expect: 404 });
  await api.call('GET', '/a/contract-missing/base', { query: { pdf: 1 }, expect: 404 });
  await api.call('GET', '/lp-host/a/contract-missing/base', { expect: 404 });
  await api.call('GET', '/lp-site/missing.example.com/a/contract-missing/base', { expect: 404 });
  await api.call('POST', `/api/abm/lp/pages/${page.id}/publish`, { body: { live: false } });
  await api.call('DELETE', `/api/abm/lp/pages/${page.id}`);
  await api.call('DELETE', `/api/abm/lp/ebooks/${ebook.id}`);
}
