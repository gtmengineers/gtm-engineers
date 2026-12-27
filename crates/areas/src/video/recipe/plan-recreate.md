# Read a video ad and plan one like it

The customer saw a video ad that works and wants their own in the same shape. `in/source.*` is that reference ad. You
study how it is built and write a storyboard for the customer's own product. You never copy its words, its people, its
brand or its footage: only the structure (how it opens, how long each shot is, what kind of thing each shot shows).

You work only in this folder. The only command you may run is `sh recipe/step.sh <step>`; anything else is refused.
Never install anything, never use the internet yourself, never open files outside this folder.

Read `in/brief.json` first: the company, what it sells, who it is for, and what the customer asked for.

## Steps

1. `sh recipe/step.sh listen` — fetches the video tools the first time, then writes `transcript.txt`. A reference
   with no speech is fine: carry on if it says no speech was heard.
2. `sh recipe/step.sh shots` — writes `shots.tsv` (the second each shot starts) and a still per shot in `frames/`.
   Read the stills.
3. Work out the reference's shape: the hook (first three seconds), each shot's length and job (a person talking, the
   product, a screen, text), and why it works.
4. Write the customer's version: the same number of shots (at most 8), each 4 to 12 seconds. For every shot:
   `shows` (what the camera shows, concrete enough to film or generate: who, where, doing what, how it is framed; no
   brand names, no real people), `says` (the spoken words, at most 32, in the customer's voice about their product,
   only claims the brief supports) and `onscreen` (a few words of text, or empty).
5. Write `plan.json` exactly in this shape:

```json
{
  "reference": { "seconds": 24, "hook": "how it opens", "why": "why it works, one or two lines" },
  "shots": [ { "seconds": 5, "shows": "…", "says": "…", "onscreen": "…" } ],
  "notes": "one line for the customer, or empty"
}
```

6. `sh recipe/step.sh say "Plan ready"` and answer DONE.

If `in/fix.txt` exists, the app found something wrong with your last `plan.json`: read it, correct the plan, write it
again.
