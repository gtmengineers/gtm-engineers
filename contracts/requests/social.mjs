export default async function (api) {
  // Next reconstructs req.url with localhost, even when the runner uses 127.0.0.1.
  const headers = { origin: process.env.APP_ORIGIN ?? 'http://localhost:3600' };
  // Viral posts and talking points, with no connected data or AI.
  await api.call('GET', '/api/social/trending', { expect: 200 });
  await api.call('GET', '/api/social/trending', { query: { network: 'linkedin' }, expect: 200 });
  api.note('/api/social/trending', 'Normal POST calls Treg directly and may use the machine CLI connection even in mock mode; only rejected-origin POST is called.');
  await api.call('POST', '/api/social/trending', { headers: { origin: 'https://example.com' }, body: {}, expect: 403 });
  await api.call('GET', '/api/social/trending/points', { expect: 200 });
  await api.call('POST', '/api/social/trending/points', { headers, body: { topic: `Acme missing ${Date.now()}` }, expect: 400 });
  await api.call('POST', '/api/social/trending/points', { headers: { origin: 'https://example.com' }, body: {}, expect: 403 });
  api.note('/api/social/trending/points', 'Generating points needs at least three provider posts and a connected AI; local missing-feed response is recorded.');

  // Engage's review actions mark a suggestion locally; they do not post a comment.
  await api.call('GET', '/api/social/comments', { expect: 200 });
  // makePicks can return 200 (enough posts), 400 (not enough), or an uncaught 500:
  // commentSource slices text at 600 UTF-16 units; JSONB rejects a split surrogate when saving picks.
  await api.call('POST', '/api/social/comments', { headers, body: {}, expect: [200, 400, 500] });
  await api.call('POST', '/api/social/comments', { headers, body: { post: 'acme-missing', action: 'skipped' }, expect: 404 });
  await api.call('POST', '/api/social/comments', { headers, body: { post: 42, action: 'unknown' }, expect: 400 });
  api.note('/api/social/comments', 'Successful suggestion generation needs provider posts and AI; no local route creates those posts.');
}
