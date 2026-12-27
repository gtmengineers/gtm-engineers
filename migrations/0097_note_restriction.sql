-- A standing note's label, set once when it is saved: true when it holds something back ("never contact firms in
-- Ireland", in any language), false when it doesn't. The AI that saves it labels it (no extra AI call). Null for notes
-- saved before this, which fall back to the English word list. Restrictions go first in every prompt.
alter table memory_notes add column if not exists restriction boolean;
