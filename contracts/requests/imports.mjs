export default async function (api) {
  // Swipe's import settings: X is not configured, so all gated actions return 503.
  await api.call('GET', '/api/imports/x/status', { expect: 200 });
  await api.call('GET', '/api/imports/x/start', { expect: 503 });
  await api.call('GET', '/api/imports/x/callback', { query: { error: 'access_denied' }, expect: 503 });
  await api.call('POST', '/api/imports/x/sync', { expect: 503 });
  await api.call('PATCH', '/api/imports/x/sync', { body: { syncDaily: false }, expect: 503 });
  await api.call('DELETE', '/api/imports/x/sync', { expect: 503 });
  api.note('/api/imports/x/sync', 'Successful import needs an external X account; local not_configured gate is recorded for each method.');
  api.note('/api/imports/x/callback', 'Successful callback exchanges a provider code; only the unconfigured response is called.');
}
