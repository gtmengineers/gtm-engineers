export default async function (api) {
  // Next reconstructs req.url with localhost, even when the runner uses 127.0.0.1.
  const headers = { origin: process.env.APP_ORIGIN ?? 'http://localhost:3600' };
  // The editor starts an AI writing job, then polls it; without an AI it fails locally.
  const made = await api.call('POST', '/api/infographics/make', { headers, body: {
    action: 'make', igId: `acme-${Date.now()}`, kind: 'single',
    source: { kind: 'idea', text: 'Three ways Acme Test makes planning easier.' },
    look: { name: 'Acme Test', layout: 'One bold heading and three numbered points', finish: 'Flat blue and white' },
    brand: { name: 'Acme Test', colors: ['#123456'], fonts: { head: 'Arial', body: 'Arial' } },
    who: { name: 'Acme Test', site: 'example.com' },
  }, expect: 200 });
  if (made.json?.job) await api.call('GET', '/api/infographics/make', { query: { job: made.json.job }, expect: 200 });
  await api.call('POST', '/api/infographics/make', { headers, body: {}, expect: 400 });
  await api.call('GET', '/api/infographics/make', { query: { job: 'acme-missing' }, expect: 404 });

  // Without R2, apiPicture fails on storing its reference before calling any image provider.
  const illustration = await api.call('POST', '/api/infographics/illustrate', { headers, body: {
    igId: `acme-${Date.now()}`, mode: 'create',
    slides: [{ blueprint: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aS1sAAAAASUVORK5CYII=', words: ['Acme Test'], role: 'single' }],
    palette: ['#123456'], brand: { name: 'Acme Test' },
    style: { name: 'Simple', hint: 'Flat shapes' }, template: { name: 'Single' },
  }, expect: 200 });
  if (illustration.json?.job) await api.call('GET', '/api/infographics/illustrate', { query: { job: illustration.json.job }, expect: 200 });
  // Input validation and a job that does not exist.
  await api.call('POST', '/api/infographics/illustrate', { headers, body: { slides: [] }, expect: 400 });
  await api.call('GET', '/api/infographics/illustrate', { query: { job: 'acme-missing' }, expect: 404 });
  api.note('/api/infographics/illustrate', 'Start/poll work locally, but the job cannot complete without storage and an external image provider; no image provider is contacted without R2.');
  await api.call('GET', '/api/infographics/file', { query: { k: '../acme-missing.png' }, expect: 404 });
  api.note('/api/infographics/file', 'No generated file exists without an AI/image provider; missing-file behaviour is recorded.');
}
