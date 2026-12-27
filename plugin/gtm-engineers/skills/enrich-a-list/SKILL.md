---
name: enrich-a-list
description: Enrich a GTM Engineers table — add columns like work email, LinkedIn URL, headcount, tech used, or an AI-written line per row — and run them. Use when the person wants to fill in, enrich, find emails for, or score rows in a table.
---

# Enrich a list

Uses the `gtm-engineers` tools. If they aren't available, tell the person to run `/mcp` and sign in.

1. Find the table: `list_tables`, then `describe_table` to see its columns, brief and row count.
2. See what's possible: `list_operations` (each operation's inputs). Pick operations by what they do, not by any supplier name.
3. Add one column at a time with `add_column`:
   - Lookup of one value: `kind: "enrichment"`, `config: { op, input: { field: "{{existing_column}}" } }`.
   - Try several sources until one answers (emails): `kind: "waterfall"` with `steps`, plus `verify` so only valid emails count.
   - A written line or a judgement per row: `kind: "ai"` or `"judge"` with a prompt that uses `{{column}}` values.
   - Keys are lowercase_with_underscores; later columns refer to them as `{{key}}`.
4. **Test on 5 rows first**: `query_rows` (limit 5) to get row ids, `run_columns` with those `row_ids`, then `get_run` until done and `query_rows` to show the results.
5. If they look right, ask before running the rest (it uses paid data): `run_columns` with `only_missing: true`.
6. Show a short summary: how many filled, how many empty, any grouped errors from `get_run`.

Rules
- Never type values into cells yourself.
- Don't delete columns or rows unless the person asks.
