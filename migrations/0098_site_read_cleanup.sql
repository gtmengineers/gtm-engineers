-- A test run: the first site read saved junk into the company profile. Clean what's already saved; the
-- read itself now keeps only real names, real proof and whole clauses (site_digest.rs / site_first.rs).

-- 1. Competitors that are page headings or feature lines ("Your infrastructure, set up", "One owner per channel",
--    "Every draft checked", "A weekly review", "Yours to keep"). Only rows with no website: a named site stays.
delete from wh.records r
 where r.kind = 'frame.COMPETITORS' and r.key <> '='
   and coalesce(r.doc->'value'->>'domain', '') = ''
   and (
     coalesce(r.doc->'value'->>'name', '') ~ '[,;…"“”]'
     or coalesce(r.doc->'value'->>'name', '') ~* '^(a|an|the|your|yours|our|ours|my|we|you|one|every|each|all|any|no|why|how|what|when|where|who|get|see|try|start|make|built|made|more|less|this|that|these|those|it|its|free|only|just|keep|run|find|let)( |$)'
     or coalesce(r.doc->'value'->>'name', '') ~ ' (?!(of|and|for|by|de|la|le|von|van|the)( |$))[a-z]'
   );

-- 2. Brand colours that are a page background or ink, not a brand (near-white like #f7f9fc, near-black).
update wh.records r
   set doc = jsonb_set(r.doc, '{value,colours}', coalesce((
         select jsonb_agg(c) from jsonb_array_elements(r.doc->'value'->'colours') c
          where not (c #>> '{}' ~* '^#([e-f][0-9a-f]){3}$' or c #>> '{}' ~* '^#([0-1][0-9a-f]){3}$'
                     or c #>> '{}' ~* '^#[e-f]{3}$' or c #>> '{}' ~* '^#[0-1]{3}$')), '[]'::jsonb)),
       updated_at = now()
 where r.kind = 'frame.BRAND' and r.key = '='
   and jsonb_typeof(r.doc->'value'->'colours') = 'array'
   and exists (select 1 from jsonb_array_elements(r.doc->'value'->'colours') c
                where c #>> '{}' ~* '^#([e-f][0-9a-f]){3}$' or c #>> '{}' ~* '^#([0-1][0-9a-f]){3}$'
                   or c #>> '{}' ~* '^#[e-f]{3}$' or c #>> '{}' ~* '^#[0-1]{3}$');

-- 3. A voice / tone cut off mid-thought with "…" ("…, 'without it…"): cut back to the last whole clause.
update wh.records r
   set doc = jsonb_set(r.doc, '{value,voice}', to_jsonb(btrim(regexp_replace(regexp_replace(r.doc->'value'->>'voice',
         '\s*[''"“‘][^''"”’]*…$', ''), '[\s,;:.\-–—]*…$', ''), ' ,;:')), true),
       updated_at = now()
 where r.kind = 'frame.BRAND' and r.key = '=' and coalesce(r.doc->'value'->>'voice', '') like '%…';
update wh.records r
   set doc = jsonb_set(r.doc, '{value,tone}', to_jsonb(btrim(regexp_replace(regexp_replace(r.doc->'value'->>'tone',
         '\s*[''"“‘][^''"”’]*…$', ''), '[\s,;:.\-–—]*…$', ''), ' ,;:')), true),
       updated_at = now()
 where r.kind = 'frame.COMPANY' and r.key = '=' and coalesce(r.doc->'value'->>'tone', '') like '%…';

-- 4. "Proof" that is a note about what the site lacks or about someone else's prices.
update wh.records r
   set doc = jsonb_set(r.doc, '{value,proof}', coalesce((
         select jsonb_agg(p) from jsonb_array_elements(r.doc->'value'->'proof') p
          where not (p #>> '{}' ~* '\y(illustrative|placeholder|sample screens?|no real customers?|names no|were retired|was retired|discontinued|(the )?site (says|states|names|doesn''t|does not|has no|lists no))\y')), '[]'::jsonb)),
       updated_at = now()
 where r.kind = 'frame.COMPANY' and r.key = '='
   and jsonb_typeof(r.doc->'value'->'proof') = 'array'
   and exists (select 1 from jsonb_array_elements(r.doc->'value'->'proof') p
                where p #>> '{}' ~* '\y(illustrative|placeholder|sample screens?|no real customers?|names no|were retired|was retired|discontinued|(the )?site (says|states|names|doesn''t|does not|has no|lists no))\y');

-- 5. Job titles run together at a comma ("head of marketing,VP Marketing").
update wh.records r
   set doc = jsonb_set(r.doc, '{value,titles}', to_jsonb(regexp_replace(r.doc->'value'->>'titles', ',(\S)', ', \1', 'g'))),
       updated_at = now()
 where r.kind = 'frame.ICPS' and r.key <> '='
   and jsonb_typeof(r.doc->'value'->'titles') = 'string'
   and r.doc->'value'->>'titles' ~ ',\S';
