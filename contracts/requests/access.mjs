export default async function (api) {
  // Company switcher: local mode has a workspace but no signed-in memberships.
  const companies = await api.call('GET', '/api/access/companies', { expect: 200 });
  await api.call('POST', '/api/access/companies', { body: { id: companies.json.current }, expect: 403 });
  await api.call('POST', '/api/access/companies', { body: {}, expect: 403 });

  api.note('/api/access/companies', 'Successful company switching needs signed-in membership rows; local mode has none, so valid and missing ids return 403.');

  // Team: copy a scoped join link, inspect it, then revoke only that new invite.
  const before = await api.call('GET', '/api/access/members', { expect: 200 });
  const card = `acme-${Date.now()}`;
  await api.call('POST', '/api/access/members', { body: { action: 'invite_link', role: 'member', card, access: { search: 'view' } }, expect: 200 });
  const team = await api.call('GET', '/api/access/members', { expect: 200 });
  const previous = new Set((before.json.invites ?? []).map((x) => x.id));
  const invite = team.json.invites?.find((x) => x.card === card && !previous.has(x.id));
  if (invite) await api.call('POST', '/api/access/members', { body: { action: 'revoke', id: invite.id }, expect: 200 });
  await api.call('POST', '/api/access/members', { body: { action: 'unknown' }, expect: 400 });
  api.note('/api/access/members', 'invite_email sends real email; only local invite_link/revoke and validation are exercised.');

  // Sign-in screens: authOn() rejects these before contacting Supabase in local mode.
  for (const [route, body] of [
    ['join', { t: 'missing-invite', name: 'Acme Test', email: 'reader@example.com', password: 'Example-only-1234' }],
    ['password', { email: 'reader@example.com', password: 'Example-only-1234', next: '/home' }],
    ['otp', { email: 'reader@example.com', code: '000000', next: '/home' }],
    ['link', { email: 'reader@example.com', next: '/home' }],
  ]) {
    await api.call('POST', `/api/access/${route}`, { body, expect: 400 });
    await api.call('POST', `/api/access/${route}`, { body: {}, expect: 400 });
    api.note(`/api/access/${route}`, 'Successful authentication needs Supabase; local mode returns 400 before auth or email calls.');
  }
}
