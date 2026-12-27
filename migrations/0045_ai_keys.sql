-- 0037_ai_keys.sql: a person's own AI API key (Anthropic, OpenAI or OpenRouter) as a second way to connect their AI.
-- One key per person, used in every company they're in, like their Claude/ChatGPT sign-in. The key is sealed (AES-256-GCM,
-- pipeline/abm/util.ts seal); only its last 4 characters are kept readable, to show which key it is.
create table if not exists ai_keys (
  user_id text primary key,
  provider text not null,                -- anthropic | openai | openrouter
  key_sealed text not null,
  hint text not null,                    -- last 4 characters, shown as "…abcd"
  model text not null,
  added_at timestamptz not null default now(),
  last_ok_at timestamptz,
  last_error text                        -- set when the provider refused the key (signed out, out of credit)
);
