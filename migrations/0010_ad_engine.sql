-- 0010_ad_engine.sql: the ad engine that thinks, and the memory of every ad it makes.
-- research → style guide → ideas → pictures (each remembering the exact request that made it) → checks → edits and
-- remixes as children of their parent → placements in ad accounts, so results trace back to the recipe.

-- One research pass for a website: what we gathered (buyers' words, the brand's and competitors' live ads) and what it cost.
create table if not exists ad_research (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null,
  url text not null,
  brand_name text,
  competitors text[] not null default '{}',
  status text not null default 'gathering',   -- gathering | ready | failed
  evidence jsonb not null default '{}',        -- { site, reddit[], ads: { brand[], competitors[] } }
  cost_usd numeric not null default 0,
  error text,
  created_by text,
  created_at timestamptz not null default now(),
  done_at timestamptz
);
create index if not exists ad_research_company on ad_research (company_id, created_at desc);

-- Pains, desired outcomes and objections, each with the buyer's own words and where they were found.
create table if not exists voc_items (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null,
  research_id uuid references ad_research on delete cascade,
  kind text not null,                          -- pain | outcome | objection
  text text not null,
  quote text,
  source_url text,
  source text,                                 -- reddit | ad | site
  created_at timestamptz not null default now()
);
create index if not exists voc_items_research on voc_items (research_id);

-- The brand's style guide, versioned: what every picture follows.
create table if not exists brand_style_guides (
  company_id uuid not null,
  version int not null,
  guide jsonb not null,                        -- { colors[], fonts{}, imagery, voice, do[], dont[] }
  research_id uuid,
  written_by text,
  created_at timestamptz not null default now(),
  primary key (company_id, version)
);

-- Ideas to approve before any picture is made (the plan review).
create table if not exists ad_concepts (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null,
  research_id uuid references ad_research on delete set null,
  headline text not null,
  sub text,
  cta text,
  picture_idea text not null,
  hook text,                                   -- question | number | proof | customer story | before/after | bold claim | offer
  answers text,                                -- the buyer's words it answers
  gap text,                                    -- what competitors' ads don't say
  status text not null default 'proposed',     -- proposed | approved | skipped | made
  written_by text,
  created_at timestamptz not null default now()
);
create index if not exists ad_concepts_company on ad_concepts (company_id, created_at desc);

-- Every picture made: the exact request, the file, the checks, and where it came from (an idea, or a parent it edits).
create table if not exists creatives (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null,
  kind text not null default 'image',
  concept_id uuid references ad_concepts on delete set null,
  parent_id uuid references creatives on delete set null,
  change text,                                 -- what an edit or remix changed, in words
  size text not null,
  request jsonb not null,                      -- endpoint, model, quality, size, prompt, image_urls, mask_url
  asset_key text,
  width int, height int,
  checks jsonb not null default '{}',          -- { spelling: { ok, misspelled[] } }
  status text not null default 'made',         -- making | made | failed | approved | retired
  error text,
  tags jsonb not null default '{}',            -- hook, angle, format
  job_id text,
  created_by text,
  created_at timestamptz not null default now()
);
create index if not exists creatives_company on creatives (company_id, created_at desc);
create index if not exists creatives_parent on creatives (parent_id);

-- Where a creative runs: the ad id in the ad account, and the utm_content its link carries.
create table if not exists creative_placements (
  creative_id uuid not null references creatives on delete cascade,
  platform text not null,
  account_id text,
  ad_id text not null,
  utm_content text,
  placed_at timestamptz not null default now(),
  primary key (creative_id, platform, ad_id)
);
