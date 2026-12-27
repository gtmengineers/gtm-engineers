export default async function (api) {
  // Next reconstructs req.url with localhost, even when the runner uses 127.0.0.1.
  const headers = { origin: process.env.APP_ORIGIN ?? 'http://localhost:3600' };
  // Save the same multipart metadata and pasted picture used by the Swipe dialog.
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aS1sAAAAASUVORK5CYII=', 'base64');
  const saved = await api.call('POST', '/api/swipe/save', { headers, form: {
    meta: JSON.stringify({ url: 'https://example.com/acme', title: `Acme Test ${Date.now()}`, selection: 'A made-up product message for Acme Test.', note: 'Synthetic swipe example', folder: 'Acme Test', type: 'ad', w: 1, h: 1 }),
    shot: new Blob([png], { type: 'image/png' }),
  }, expect: 200 });
  await api.call('POST', '/api/swipe/save', { headers, form: { meta: '{invalid' }, expect: 400 });
  const inbox = await api.call('GET', '/api/swipe/inbox', { expect: 200 });
  const item = inbox.json?.items?.find((x) => x.id === saved.json?.id);
  if (!item?.shot) api.note('/api/swipe/file', 'Production disables disk uploads without R2, so the save returns picture: off and has no file key; missing-file GET is called.');
  if (item?.shot) await api.call('GET', '/api/swipe/file', { query: { k: item.shot }, expect: 200 });
  await api.call('GET', '/api/swipe/file', { query: { k: '../missing.png' }, expect: 404 });
  await api.call('POST', '/api/swipe/inbox', { headers, body: '{invalid', expect: 400 });
  await api.call('POST', '/api/swipe/inbox', { headers, body: { ack: saved.json?.id ? [saved.json.id] : [] }, expect: 200 });
  await api.call('GET', '/api/swipe/inbox', { expect: 200 });
}
