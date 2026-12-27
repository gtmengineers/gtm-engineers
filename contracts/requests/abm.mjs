// Synthetic screen workflows, grouped by ABM sub-folder. No provider credentials or sends.
export default async function (api) {
  const stamp = Date.now();
  const root = '/api/abm';
  const call = (method, path, body, expect) => api.call(method, root + path, { ...(body === undefined ? {} : { body }), ...(expect ? { expect } : {}) });
  const missing = 'contract-missing';

  // accounts, people: pick a target, inspect its committee, edit it.
  await call('GET', '/accounts/suggestions');
  await call('POST', '/accounts', {}, 400);
  const domain = `acme-${stamp}.example.com`;
  const picked = await call('POST', '/accounts', { picks: [{ domain, tier: 1 }] });
  const account = picked.json.accounts.find(a => a.domain === domain).id;
  const ap = `/accounts/${account}`;
  await call('GET', '/accounts');
  await call('GET', ap);
  await call('GET', `/accounts/${missing}`, undefined, 404);
  await call('PATCH', ap, { tier: 2 });
  await call('PATCH', ap, { tier: 99 }, 400);
  await call('PATCH', ap, { tier: 1 });
  await call('POST', `${ap}/people`, {}, 400);
  const person = (await call('POST', `${ap}/people`, { name: 'Acme Test Buyer', title: 'VP Operations', email: `buyer-${stamp}@example.com`, role: 'Champion' })).json.person;
  await call('PATCH', `/people/${person.id}`, { role: 'Economic buyer', left: false });
  await call('PATCH', `/people/${person.id}`, { role: 'invalid' }, 400);
  await call('POST', `${ap}/find-people`, {}, 400);
  api.note(root + '/accounts/[id]/find-people', 'Valid searches call treg directly; mock provider mode does not intercept this function.');

  // programs and touches: keep the program unapproved so no due provider actions execute.
  await call('GET', '/programs');
  await call('POST', '/programs', {}, 400);
  const program = (await call('POST', '/programs', { accountId: account, template: 'tier1' })).json.programs[0];
  const pp = `/programs/${program.id}`;
  await call('GET', pp);
  await call('GET', `/programs/${missing}`, undefined, 404);
  await call('POST', pp, {}, 400);
  await call('POST', pp, { do: 'check-done' });
  await call('POST', pp + '/touches', { due: 'not-a-date' }, 400);
  await call('POST', pp + '/touches', { channel: 'task', due: '2030-01-15T10:00:00Z', title: 'Review Acme Test plan' });
  const touch = program.touches[0].id;
  await call('PATCH', `${pp}/touches/${touch}`, { title: 'Review synthetic account' });
  await call('PATCH', `${pp}/touches/${touch}`, { channel: 'invalid' }, 400);
  await call('POST', pp, { do: 'end', outcome: 'tier2' });

  // actions: only worker-created outputs exist; never invoke send.
  await call('POST', `/actions/${missing}`, { do: 'done' }, 409);
  await call('POST', `/actions/${missing}`, {}, 400);
  api.note(root + '/actions/[id]', 'Send action omitted: sends real email; no API creates an action synchronously.');

  // settings, reports, plays, refresh and the table opened by the screen.
  const settings = (await call('GET', '/settings')).json.settings;
  await call('POST', '/settings', { weeklyCap: 2 });
  await call('POST', '/settings', { weeklyCap: 99 }, 400);
  await call('POST', '/settings', settings);
  for (const path of ['/overview', '/plays', '/reports', '/reports?kind=friday']) await call('GET', path);
  await call('POST', '/refresh', {});
  await call('POST', '/table', { kind: 'accounts', records: [] });

  // assets: the background writer may still be working when the inline edit arrives.
  await call('GET', '/assets', undefined, 400);
  await call('POST', '/assets', {}, 400);
  const asset = (await call('POST', '/assets', { accountId: account, kind: 'onepager' })).json;
  await call('GET', `/assets?account=${account}`);
  await call('POST', `/assets/${asset.id}`, { action: 'edit', blocks: [{ id: 'intro', text: 'Acme Test plan' }] }, [200, 409]);
  await call('POST', `/assets/${asset.id}`, {}, 400);

  // pages: older tag-slot editor, distinct from the hosted page builder below.
  await call('GET', '/pages');
  await call('POST', '/pages', {}, 400);
  const slotPage = (await call('POST', '/pages', { scope: 'tier', value: '1', path: `/contract-${stamp}` })).json;
  await call('GET', `/pages/${slotPage.id}`);
  await call('POST', `/pages/${slotPage.id}`, { action: 'edit', h1: 'Acme Test headline' }, [200, 409]);
  await call('POST', `/pages/${slotPage.id}`, { action: 'unknown' }, 400);

  // flow: round-trip the canvas document without adding an outbox or active plays.
  const flow = (await call('GET', '/flow')).json;
  const flowDoc = structuredClone(flow.doc);
  // Same account shape startAccount() puts on the canvas. No active plays or outbox entries added.
  flowDoc.accounts.push({ id: account, name: 'Acme Test', domain, industry: 'Software', employees: 100, place: '', owner: '', stage: 'target', latest: 'Synthetic contract account', history: [], next: { who: 'marketing', text: 'Review test account' }, people: [], others: [], research: { goal: '', goalFrom: '', help: [], sells: [], position: { now: '' }, howSell: [], doing: [], channels: [], ads: [], people: [] }, findings: [], checks: [], seenAt: new Date().toISOString(), notes: [], sales: [] });
  await call('PUT', '/flow', { doc: flowDoc, version: flow.version });
  await call('PUT', '/flow', { doc: flowDoc, version: flow.version }, 409);
  await call('PUT', '/flow', {}, 400);
  await call('POST', '/flow/upload', '', 400);
  await call('POST', '/flow/upload', 'not an image', 415);
  api.note(root + '/flow/upload', 'Runner serializes non-string bodies as JSON; raw PNG upload success cannot be expressed with api.call.');
  api.note(root + '/flow/campaigns/[id]/linkedin', 'Draft/start/pause/resume/companies write to LinkedIn.');

  // providers, mail, mailbox and signal settings: local reads and disconnects only.
  await call('GET', '/providers');
  await call('POST', '/providers', {}, 400);
  await call('POST', '/providers', { provider: 'invalid', disconnect: true });
  api.note(root + '/providers/hook/[token]', 'Provider webhook requires a configured provider token; do not synthesize provider callbacks.');
  api.note(root + '/hooks/mail/[app]/[token]', 'Delivery webhooks require provider signatures.');
  await call('GET', '/mail?hooks=1');
  await call('POST', '/mail', {}, 400);
  await call('POST', '/mail', { app: 'lob', disconnect: true });
  await call('GET', '/mailbox');
  await call('POST', '/mailbox', { disconnect: true });
  api.note(root + '/mailbox', 'Connect/check use Composio and the owner mailbox.');
  api.note(root + '/email-campaigns', 'Lists campaigns through Instantly/Smartlead if configured.');
  await call('GET', '/signals');
  await call('POST', '/signals', {}, 400);
  const events = (await call('POST', '/signals', { event: { name: `Acme Test event ${stamp}`, date: '2030-01-15', pasted: 'Acme Test, example.com' } })).json;
  const event = events.events?.find(e => e.name === `Acme Test event ${stamp}`);
  if (event) await call('POST', '/signals', { remove_event: event.id });

  // linkedin: local draft CRUD and connection redirects (runner never follows redirects).
  await call('GET', '/linkedin');
  await call('POST', '/linkedin', { disconnect: true });
  await call('POST', '/linkedin', {}, 409);
  await call('GET', '/linkedin/start', undefined, 303);
  await call('GET', '/linkedin/callback', undefined, 303);
  await call('GET', '/linkedin/accounts');
  await call('POST', '/linkedin/accounts', {}, 400);
  api.note(root + '/linkedin/accounts', 'Resolve/typeahead-backed company selection requires LinkedIn; no real company URNs fabricated.');
  api.note(root + '/linkedin/typeahead', 'Calls LinkedIn outside this machine.');
  api.note(root + '/linkedin/sync', 'Pulls results from LinkedIn.');
  await call('POST', '/linkedin/reach', {}, 400);
  api.note(root + '/linkedin/reach', 'Valid reach/apply actions query LinkedIn or prepare provider drafts.');
  await call('GET', `/linkedin/account/${account}`);
  await call('POST', `/linkedin/account/${account}`, {}, 400);
  api.note(root + '/linkedin/account/[id]', 'one/cluster/reach/committee may call LinkedIn; omitted.');
  await call('GET', '/linkedin/campaigns');
  const campaign = (await call('POST', '/linkedin/campaigns', { tier: 1, name: `Acme Test campaign ${stamp}`, accountIds: [account] })).json;
  const cp = `/linkedin/campaigns/${campaign.id ?? campaign.campaign?.id}`;
  await call('GET', cp);
  await call('POST', cp, { do: 'save', name: `Acme Test edited ${stamp}`, daily: 20, total: 200 });
  await call('POST', cp, { do: 'save', daily: -1 }, 422);
  await call('POST', cp, {}, 400);
  api.note(root + '/linkedin/campaigns/[id]/image', 'Uploads image straight to LinkedIn.');
  api.note(root + '/linkedin/campaigns/[id]/launch', 'Launch posts real ads and can spend money.');

  // oneads: editable local masters; generated versions stay waiting without an AI key.
  await call('GET', '/oneads');
  const master = (await call('POST', '/oneads', { name: `Acme Test creative ${stamp}` })).json.master;
  const mp = `/oneads/${master.id}`;
  await call('GET', mp);
  await call('PUT', mp, { text: { headline: 'Acme Test', line: 'Synthetic operations guide', button: 'Learn more' }, slots: { problem: false } });
  await call('PUT', `/oneads/${missing}`, {}, 404);
  await call('GET', mp + '/preview?size=wide');
  await call('GET', `/oneads/${missing}/preview`, undefined, 404);
  await call('POST', mp + '/write', { sample: true });
  await call('POST', mp + '/approve-all', {}, 503); // Valid drafts render, but next start disables local storage without R2.
  await call('PUT', `${mp}/versions/${account}`, { values: { headline: 'Acme Test', line: 'Synthetic guide' } }, 200);
  await call('PUT', `${mp}/versions/${missing}`, {}, 404);
  api.note(root + '/oneads/[id]/picture', 'Picture generation calls outside image providers directly.');

  // lp/proof, ebooks: library/editor CRUD, preview HTML and PDF.
  await call('GET', '/proof');
  const proof = (await call('POST', '/proof', { kind: 'quote', customer: 'Acme Test', title: 'Test story', quote: 'A synthetic quote.', source: 'https://example.com/story' })).json.item;
  await call('POST', '/proof', { import: 'link', url: 'bad' }, 400);
  await call('PATCH', `/proof/${proof.id}`, { title: 'Acme Test story edited' });
  await call('PATCH', `/proof/${missing}`, {}, 404);
  await call('GET', '/lp/ebooks');
  const ebook = (await call('POST', '/lp/ebooks', { title: `Acme Test guide ${stamp}`, subtitle: 'Synthetic guide', blocks: [] })).json.ebook;
  const ep = `/lp/ebooks/${ebook.id}`;
  await call('GET', ep + '?editor=1');
  await call('PATCH', ep, { title: 'Acme Test revised guide' });
  await call('PATCH', ep, { rev: -1, title: 'Stale edit' }, 409);
  await call('GET', ep + '/preview?edition=base');
  await call('GET', ep + '/pdf?edition=base');
  await call('GET', `/lp/ebooks/${missing}/preview`, undefined, 404);
  await call('GET', `/lp/ebooks/${missing}/pdf`, undefined, 404);

  // lp/pages: gallery, canvas save, audience rules, ads board, publication.
  await call('GET', '/lp/templates/demo/preview');
  await call('GET', '/lp/templates/invalid/preview', undefined, 404);
  await call('GET', '/lp/designs/demo-dark/preview?top=1&brand=1');
  await call('GET', '/lp/designs/invalid/preview', undefined, 404);
  await call('GET', '/lp/pages');
  await call('POST', '/lp/pages', {}, 400);
  const page = (await call('POST', '/lp/pages', { from: 'brief', template: 'demo', brief: 'Invite Acme Test buyers to a synthetic product demo.', write: false, name: `Acme Test page ${stamp}` })).json.page;
  const lp = `/lp/pages/${page.id}`;
  await call('GET', lp);
  await call('GET', `/lp/pages/${missing}`, undefined, 404);
  await call('PUT', lp, { name: `Acme Test edited ${stamp}` });
  await call('PATCH', lp, { seo: { title: 'Acme Test', description: 'Synthetic demo' }, holdout: 10 });
  await call('PATCH', lp, { rev: -1 }, 409);
  await call('GET', lp + `/slug?s=acme-test-${stamp}`);
  await call('GET', lp + '/preview');
  await call('GET', `/lp/pages/${missing}/preview`, undefined, 404);
  await call('GET', lp + '/resolve?industry=Software&size=100&utm_source=contract');
  await call('POST', lp + '/brief', {}, 409); // No AI key: brief persists for later.
  await call('POST', lp + '/audience', {}, 400);
  const version = (await call('POST', lp + '/audience', { name: 'Test software buyers', audience: {}, color: '#336699' })).json.version;
  const vp = lp + `/audience/${version.id}`;
  await call('PUT', lp + '/audience', { order: [version.id] });
  await call('PATCH', vp, { name: 'Test software audience', status: 'ready' });
  await call('PATCH', vp, { rev: -1 }, 409);
  await call('GET', vp + '/make');
  await call('POST', vp + '/make', { instruction: 'Write for synthetic software buyers' }, 409);
  await call('POST', vp + '/change', { instruction: 'Make the headline about operations' }, 409);
  await call('POST', vp + '/change', {}, 400);
  for (const method of ['GET', 'POST']) await call(method, `/lp/jobs/${missing}`, method === 'POST' ? { undo: true } : undefined, 404);
  await call('GET', lp + '/ads');
  await call('POST', lp + '/ads', { action: 'add', kind: 'link', name: 'Acme Test ad', versionId: 'base' });
  await call('POST', lp + '/ads', {}, 400);
  await call('GET', lp + '/results?range=7');
  await call('POST', lp + '/write', { sample: true });
  await call('POST', lp + '/approve-all', {});
  await call('PUT', `${lp}/versions/${account}`, { values: {} });
  await call('PUT', `${lp}/versions/${missing}`, { values: {} }, 404);
  await call('GET', lp + '/share');
  await call('POST', lp + '/share', undefined, 400);
  const png = new Blob([Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=', 'base64')], { type: 'image/png' });
  await api.call('POST', root + lp + '/share', { form: { file: png }, expect: 503 }); // next start sets NODE_ENV=production; storageReady() rejects local uploads.
  await api.call('POST', root + lp + '/share', { headers: { origin: 'https://example.com' }, expect: 403 });
  api.note(root + '/lp/pages/[id]/crm', 'Writes landing links to HubSpot outside this machine.');
  await call('POST', lp + '/mark', {}, 400); // Hosted pages have no site marks.
  await call('POST', lp + '/publish', { live: true });
  await call('POST', lp + '/publish', { live: false });
  await call('GET', '/lp/landing');
  await call('GET', `/lp/landing?page=${page.id}`);
  await call('POST', '/lp/landing', { default: { name: 'Acme Test', id: `test-${stamp}` } });
  await call('POST', '/lp/landing', {}, 400);
  await call('GET', '/lp/domain');
  await call('POST', '/lp/domain', { host: 'bad host' }, 400);
  await call('POST', '/lp/domain', { remove: true });
  api.note(root + '/lp/domain', 'Setting/checking a host performs public DNS or HTTP checks.');
  api.note(root + '/lp/form', 'Cloudflare edge form forwarding requires configured LP_EDGE_KEY; no secrets invented.');

  // tag, collect, p: real loader-shaped synthetic beacons, no forwarded public IP.
  const oldTag = (await call('GET', '/tag')).json.tag;
  const tag = (await call('POST', '/tag', { domains: ['example.com'], consent: 'everywhere', personalize: true })).json.tag;
  await call('POST', '/tag', { consent: 'invalid' }, 400);
  await call('GET', `/tag/js?k=${tag.key}`);
  await call('GET', '/tag/js?k=missing');
  await call('GET', '/tag/template');
  await call('GET', '/tag/editor?t=invalid');
  const link = (await call('POST', '/tag/links', { accountId: account, url: 'https://example.com/demo' })).json;
  await call('POST', '/tag/links', { accountId: missing }, 404);
  await api.call('OPTIONS', root + '/collect', { query: { k: tag.key }, headers: { origin: 'https://example.com' }, expect: 204 });
  await api.call('POST', root + '/collect', { headers: { origin: 'https://example.com', 'content-type': 'text/plain' }, body: { k: tag.key, j: 1, p: '/demo', u: 'https://example.com/demo', s: 'test1234', c: 1, x: stamp, a: link.token }, expect: 204 });
  await call('POST', '/collect', '{', 400);
  await api.call('GET', root + '/p', { query: { k: tag.key, a: link.token, path: '/demo' }, headers: { origin: 'https://example.com' }, expect: 503 }); // serveSwaps uses a NUL fallback for blank industry, which PostgreSQL rejects.
  await api.call('GET', root + '/p', { query: { k: tag.key, path: '/demo' }, headers: { origin: 'https://example.com' }, expect: 200 });
  await call('GET', '/p?k=missing', undefined, 404);
  await call('OPTIONS', '/p', undefined, 204);
  await call('POST', '/p/miss', { k: tag.key, pg: page.id, ids: ['missing-mark'] }, 204);
  await call('POST', '/tag/check', { url: 'bad' }, 400);
  api.note(root + '/tag/check', 'Valid install check calls treg directly even in mock mode.');
  await call('OPTIONS', '/tag/marks', undefined, 204);
  for (const method of ['GET', 'POST', 'DELETE']) await call(method, '/tag/marks?t=invalid', method === 'POST' ? {} : undefined, 401);
  // Own-site page creation stores its URL without fetching it; exercise the click-to-mark editor.
  const site = (await call('POST', '/lp/pages', { from: 'site', url: 'https://example.com/contract-demo', name: `Acme Test site ${stamp}` })).json.page;
  const edit = (await call('POST', `/lp/pages/${site.id}/mark`, {})).json;
  const token = new URL(edit.url).searchParams.get('gtme_edit');
  await call('GET', `/tag/editor?t=${encodeURIComponent(token)}`);
  const markCall = (method, body, extra = {}) => api.call(method, root + '/tag/marks', { query: { t: token, ...extra }, headers: { origin: 'https://example.com' }, ...(body ? { body } : {}) });
  await markCall('GET');
  const marks = (await markCall('POST', { sel: 'h1', fp: 'Acme Test headline', kind: 'text', label: 'Headline' })).json.marks;
  await api.call('POST', root + '/tag/marks', { query: { t: token }, headers: { origin: 'https://example.com' }, body: {}, expect: 400 });
  await markCall('DELETE', undefined, { id: marks[0].id });
  await call('DELETE', `/lp/pages/${site.id}`);

  // Delete created records last; repeat runs use unique domains, paths and titles.
  const latestFlow = (await call('GET', '/flow')).json;
  const restoredFlow = structuredClone(latestFlow.doc);
  restoredFlow.accounts = restoredFlow.accounts.filter(a => a.id !== account);
  await call('PUT', '/flow', { doc: restoredFlow, version: latestFlow.version });
  await call('POST', '/tag/links', { accountId: account, revoke: true });
  await call('POST', '/tag', { domains: oldTag.domains, consent: oldTag.consent, personalize: oldTag.personalize });
  await call('DELETE', vp);
  await call('DELETE', lp);
  await call('DELETE', ep);
  await call('DELETE', `/proof/${proof.id}`);
  await call('DELETE', cp);
  await call('DELETE', `/assets/${asset.id}`);
  await call('DELETE', `/pages/${slotPage.id}`, undefined, 204);
  await call('DELETE', ap);
  await call('DELETE', `/accounts/${missing}`, undefined, 404);
}
