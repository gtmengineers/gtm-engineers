export default async function (api) {
  // Create a local connect link, then revoke it before using it so Nango is never reached.
  const person = `acme-${Date.now()}`;
  const invite = await api.call('POST', '/api/connections/linkedin/people', { body: {
    action: 'invite', person, name: 'Acme Test Teammate',
  }, expect: 200 });
  const token = new URL(invite.json.url).pathname.split('/').pop();
  await api.call('POST', '/api/connections/linkedin/people', { body: { action: 'revoke', id: invite.json.id }, expect: 200 });
  await api.call('POST', `/api/connect/linkedin/${token}`, { expect: 409 });
  await api.call('POST', '/api/connect/linkedin/invalid', { expect: 409 });
  await api.call('GET', `/api/connect/linkedin/${token}/done`, { query: { status: 'failed' }, expect: 303 });
  await api.call('POST', '/api/connections/linkedin/people', { body: { action: 'remove', person }, expect: 200 });
  api.note('/api/connect/linkedin/[token]', 'An active invite starts external LinkedIn sign-in through Nango; revoked-token and invalid-token responses are called.');
  api.note('/api/connect/linkedin/[token]/done', 'An active invite refreshes Nango; the revoked-token redirect is recorded instead.');
}
