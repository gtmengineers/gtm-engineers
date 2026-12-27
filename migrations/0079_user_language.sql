-- 0079_user_language.sql: each person's language for the app (Settings › Account › Language): "de", "fr" … or null
-- for "the Mac's / browser's language". Twelve languages, the same as the website's.
alter table users add column if not exists lang text check (lang is null or lang in ('en','de','fr','es','it','nl','pt','sv','da','no','fi','ja'));
