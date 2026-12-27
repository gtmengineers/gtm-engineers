---
name: start-a-play
description: Set up an outbound play in GTM Engineers (e.g. hiring-signal outbound, champion job changes, website visitors) from the play library, answer its questions, and test it on a few records. Use when the person wants to start a play, automate outreach on a signal, or "set up a workflow" for outbound.
---

# Start a play

Uses the `gtm-engineers` tools. If they aren't available, tell the person to run `/mcp` and sign in.

1. `list_play_templates` and suggest the 1–3 that fit what they asked, in a line each. Let them pick.
2. `create_play` with that template and a plain name. It starts as a **draft**: nothing runs or sends.
3. Read the template's questions and fill what you can from the conversation; ask the rest in one message. Save with `set_play_inputs` (industry, employees_min/max, countries, personas, segment, send, crm…). A segment name is matched to Audiences (`list_segments` shows them).
4. `describe_play` to show the steps it built, in plain words.
5. `test_play`: runs on up to 10 records, writes nothing back and sends nothing. Show what came out.
6. Tell them the play is ready to review and **publish in the app** (Outbound → Plays). You can't publish or send; that stays with a person.

Rules
- Change steps only with `update_play_steps`, and say what you changed.
- Never claim anything was sent.
