export default async function (api) {
  // Next reconstructs req.url with localhost, even when the runner uses 127.0.0.1.
  const headers = { origin: process.env.APP_ORIGIN ?? 'http://localhost:3600' };
  // Google Ads screens: no account is picked; the campaign id is synthetic.
  await api.call('GET', '/api/ads/overview', { query: { range: 30 }, expect: 200 });
  await api.call('GET', '/api/ads/campaign', { query: { account: '1234567890', id: '123456', range: 30 }, expect: 502 });
  await api.call('GET', '/api/ads/campaign', { expect: 400 });
  api.note('/api/ads/campaign', 'A successful campaign read needs a real connected Google Ads account; the unpicked-account response is recorded.');

  // Keyword plans: missing plan ids and origin validation do not contact Google or data services.
  await api.call('GET', '/api/ads/keyword-plan', { expect: 200 });
  await api.call('POST', '/api/ads/keyword-plan', { headers, body: { id: '00000000-0000-4000-8000-000000000001', action: 'rename_plan', name: `Acme Test ${Date.now()}` }, expect: 400 });
  await api.call('POST', '/api/ads/keyword-plan', { headers: { origin: 'https://example.com' }, body: {}, expect: 403 });
  await api.call('GET', '/api/ads/keyword-plan/export', { query: { id: '00000000-0000-4000-8000-000000000001' }, expect: 404 });
  api.note('/api/ads/keyword-plan', 'Building a plan calls outside keyword/AI services; push creates Google campaigns. Local read, missing plan and origin validation are exercised.');
  api.note('/api/ads/keyword-plan/export', 'No plan with campaigns can be created without the external data/AI services; missing-plan download is recorded.');

  // Creative engine list and decision controls; no external research or Meta upload.
  for (const view of ['list', 'creatives', 'meta']) await api.call('GET', '/api/ads/engine', { query: { view }, expect: 200 });
  await api.call('GET', '/api/ads/engine', { query: { view: 'unknown' }, expect: 400 });
  await api.call('POST', '/api/ads/engine', { body: { action: 'decide', ids: [], approve: false }, expect: 200 });
  await api.call('POST', '/api/ads/engine', { body: {}, expect: 400 });
  api.note('/api/ads/engine', 'research fetches the website directly; upload posts to Meta. Neither external action is performed.');

  // Make an ad uses local stand-in pictures when no gateway or own key exists.
  const made = await api.call('POST', '/api/ads/make', { headers, body: {
    headline: 'Acme Test planning', sub: 'A fictional workflow product', cta: 'Learn more',
    brief: 'A blue brand card for Acme Test with a simple planning message.', kind: 'image', size: 'li-1x1', versions: 1,
    brand: { name: 'Acme Test', colors: ['#123456'], fonts: { head: 'Arial', body: 'Arial' } },
  }, expect: 200 });
  if (made.json?.job) {
    // Poll for the local image; only a ready version's returned key is read.
    for (let n = 0; n < 20; n++) {
      const job = await api.call('GET', '/api/ads/make', { query: { job: made.json.job }, expect: 200 });
      if (job.json?.state !== 'making') {
        const key = job.json?.versions?.find((v) => v.key)?.key;
        if (key) await api.call('GET', '/api/ads/file', { query: { k: key }, expect: 200 });
        else api.note('/api/ads/file', 'Production disables disk writes without R2; the stand-in job fails with no file key. Missing-file GET is called.');
        break;
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
  await api.call('POST', '/api/ads/make', { headers, body: {}, expect: 400 });
  await api.call('GET', '/api/ads/make', { query: { job: 'acme-missing' }, expect: 404 });
  await api.call('GET', '/api/ads/file', { query: { k: '../acme-missing.jpg' }, expect: 404 });

  // Creative payment preferences are local; valid provider keys must never be submitted.
  await api.call('GET', '/api/ads/keys', { expect: 200 });
  await api.call('POST', '/api/ads/keys', { headers, body: {}, expect: 400 });
  api.note('/api/ads/keys', 'POST with a valid key verifies it externally; only invalid input is submitted.');
  await api.call('PATCH', '/api/ads/keys', { headers, body: { pay: 'credits' }, expect: 200 });
  await api.call('PATCH', '/api/ads/keys', { headers, body: {}, expect: 400 });
  await api.call('DELETE', '/api/ads/keys', { headers, query: { provider: 'fal' }, expect: 200 });
  await api.call('DELETE', '/api/ads/keys', { headers, query: { provider: 'unknown' }, expect: 400 });
}
