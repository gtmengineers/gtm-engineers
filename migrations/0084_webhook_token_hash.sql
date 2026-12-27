-- 0084_webhook_token_hash.sql: webhook tokens no longer kept as plain text (security plan, sealed secrets v2). Our
-- incoming-event addresses carry a per-company token (ABM_MAIL_WEBHOOK_TOKEN for mail and gifts,
-- SENDER_WEBHOOK_TOKEN for Instantly/Smartlead). Events are matched on its SHA-256 (lookup_hash); the token itself is
-- sealed like every other secret (the app reseals these rows on its next start), so it can still be shown in Settings.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.
alter table client_secrets add column if not exists lookup_hash text;
update client_secrets set lookup_hash = encode(sha256(convert_to(value, 'UTF8')), 'hex')
 where name in ('ABM_MAIL_WEBHOOK_TOKEN', 'SENDER_WEBHOOK_TOKEN') and lookup_hash is null and value <> '';
create index if not exists client_secrets_lookup_hash on client_secrets (name, lookup_hash) where lookup_hash is not null;
