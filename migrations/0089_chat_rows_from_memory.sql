-- 0089_chat_rows_from_memory.sql: every chat kept so far (chat_memory.turns, one JSON list per chat) moved into the new
-- rows: a header per chat, one message per turn in order (seq 1, 2, …), dated evenly between the chat's first and last
-- message. The old rolling summary is not carried over: it may be a summary of a summary, and new summaries are built
-- from the original messages. chat_memory itself stays as it was (nothing reads it now). Notes the person set down as
-- standing rules (preferences) or added by hand in Company › Memory become the pinned core. Runs once, in its own
-- transaction, on the next release. Never edit it after it has been applied anywhere: fix forward with a new file.

insert into chat (company_id, id, user_id, agent, title, version, next_seq, summary, noted_seq, created_at, updated_at)
select m.company_id, m.chat_id, m.user_id, m.agent,
       left((select btrim(t->>'text') from jsonb_array_elements(m.turns) t
              where t->>'role' = 'user' and coalesce(btrim(t->>'text'), '') <> '' limit 1), 80),
       jsonb_array_length(m.turns), jsonb_array_length(m.turns) + 1, m.summary,
       least(m.noted_turns, jsonb_array_length(m.turns)), m.created_at, m.last_at
  from chat_memory m
on conflict do nothing;

insert into chat_message (company_id, chat_id, seq, role, text, job_id, created_at)
select m.company_id, m.chat_id, t.ord::int,
       case when t.v->>'role' = 'user' then 'user' else 'assistant' end,
       t.v->>'text', nullif(t.v->>'job', ''),
       m.created_at + (greatest(m.last_at, m.created_at) - m.created_at)
                      * ((t.ord - 1)::float8 / greatest(jsonb_array_length(m.turns) - 1, 1))
  from chat_memory m
 cross join lateral jsonb_array_elements(m.turns) with ordinality as t(v, ord)
 where coalesce(btrim(t.v->>'text'), '') <> ''
on conflict do nothing;

update memory_notes set pinned = true
 where forgotten_at is null and (kind = 'preference' or source_chat is null);
