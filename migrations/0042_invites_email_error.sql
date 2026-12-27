-- 0034_invites_email_error.sql: why an email invite didn't go out (null = sent or not tried), so Team and Admin can say
-- "Email didn't send · Copy join link" instead of a plain "Invited" (live fix 45).
alter table invites add column if not exists email_error text;
