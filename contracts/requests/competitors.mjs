export default async function (api) {
  // Next reconstructs req.url with localhost, even when the runner uses 127.0.0.1.
  const headers = { origin: process.env.APP_ORIGIN ?? 'http://localhost:3600' };
  // Tracking and watch controls store local settings; disable alerts to avoid scheduling site fetches.
  await api.call('GET', '/api/competitors/track', { expect: 200 });
  await api.call('POST', '/api/competitors/track', { body: { preset: 'light', domains: ['example.com'] }, expect: 200 });
  await api.call('POST', '/api/competitors/track', { body: { preset: 'missing' }, expect: 400 });
  await api.call('POST', '/api/competitors/track', { body: { identify: 'not a domain' }, expect: 400 });
  await api.call('GET', '/api/competitors/one', { query: { domain: 'example.com' }, expect: 200 });
  await api.call('GET', '/api/competitors/one', { expect: 400 });
  await api.call('GET', '/api/competitors/watch', { expect: 200 });
  await api.call('POST', '/api/competitors/watch', { body: { domain: 'example.com', alerts: false, tz: 'Asia/Kolkata', every: 'week' }, expect: 200 });
  await api.call('POST', '/api/competitors/watch', { body: { domain: '' }, expect: 400 });
  await api.call('POST', '/api/competitors/watch', { body: { seen: true }, expect: 200 });
  await api.call('POST', '/api/competitors/track', { body: { preset: 'off' }, expect: 200 });

  // A synthetic missing site's takeaway rewrite queues safely and finds no saved structure.
  await api.call('POST', '/api/competitors/structure', { body: { domain: 'missing.example.com', takeaways: true }, expect: 200 });
  await api.call('GET', '/api/competitors/structure', { expect: 200 });
  for (const view of ['glance', 'ads', 'messages', 'search', 'pages']) {
    await api.call('GET', '/api/competitors/research', { query: { view }, expect: 200 });
  }
  api.note('/api/competitors/structure', 'Normal structure scans fetch sitemaps and public pages directly; only missing-site takeaway rewrite is queued.');
  await api.call('POST', '/api/competitors/research', { headers, body: {}, expect: 400 });
  await api.call('GET', '/api/competitors/research/shot', { query: { k: 'market-landing/acme-missing.png' }, expect: 404 });
  api.note('/api/competitors/research/shot', 'A real screenshot cannot be created locally through these routes without external page capture.');
  api.note('/api/competitors/research', 'shoot_pages, read_paid and read_ads can reach external page/data/AI services; only local views and POST validation are exercised.');
  api.note('/api/competitors/track', 'identify/home fetches public websites directly; the valid settings branches and invalid identify are exercised.');
}
