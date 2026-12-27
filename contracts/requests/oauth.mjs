import { createHash } from 'node:crypto';

export default async function (api) {
  // Public discovery and CORS, including the unknown discovery kind.
  for (const kind of ['protected-resource', 'authorization-server']) {
    await api.call('GET', `/api/oauth/meta/${kind}`, { expect: 200 });
  }
  await api.call('GET', '/api/oauth/meta/missing', { expect: 404 });
  await api.call('OPTIONS', '/api/oauth/register', { expect: 200 });
  await api.call('OPTIONS', '/api/oauth/token', { expect: 200 });

  // Register a synthetic local AI client, then consent with PKCE as the authorize form does.
  const redirect = 'http://127.0.0.1:3600/acme-oauth-return';
  const client = await api.call('POST', '/api/oauth/register', { body: {
    client_name: `Acme Test ${Date.now()}`, redirect_uris: [redirect], token_endpoint_auth_method: 'none',
  }, expect: 201 });
  await api.call('POST', '/api/oauth/register', { body: { redirect_uris: [] }, expect: 400 });
  await api.call('POST', '/api/oauth/authorize', { form: {}, expect: 400 });
  const verifier = createHash('sha256').update(`acme-test-${Date.now()}`).digest('base64url');
  const challenge = createHash('sha256').update(verifier).digest('base64url');
  const consent = { client_id: client.json.client_id, redirect_uri: redirect, code_challenge: challenge, state: 'acme-test', draft: 'on' };
  await api.call('POST', '/api/oauth/authorize', { form: { ...consent, decision: 'cancel' }, expect: 303 });
  const approved = await api.call('POST', '/api/oauth/authorize', { form: { ...consent, decision: 'approve' }, expect: 303 });
  // Redirects are never followed; only this local app's freshly issued code is exchanged.
  const code = new URL(approved.headers.location).searchParams.get('code');
  if (!code) throw new Error('Local OAuth approval did not issue a code');
  const grant = await api.call('POST', '/api/oauth/token', { body: {
    grant_type: 'authorization_code', client_id: client.json.client_id, code, code_verifier: verifier, redirect_uri: redirect,
  }, expect: 200 });
  await api.call('POST', '/api/oauth/token', { body: {
    grant_type: 'refresh_token', client_id: client.json.client_id, refresh_token: grant.json.refresh_token,
  }, expect: 200 });
  await api.call('POST', '/api/oauth/token', { body: { grant_type: 'authorization_code' }, expect: 400 });
  await api.call('POST', '/api/oauth/token', { body: { grant_type: 'unsupported' }, expect: 400 });
}
