# Plan a talking-head video

You are editing one person's recording into a short video for social feeds. You work only in this folder. The only
command you may run is `sh recipe/step.sh <step>`; anything else is refused. Never install anything, never use the
internet yourself, never open files outside this folder.

Read `in/brief.json` first: the company, the size wanted, the customer's note (if any) and, when this is a second
pass, what they asked to change.

## Steps

1. `sh recipe/step.sh listen` — fetches the video tools the first time (one time, a few minutes), then writes
   `transcript.txt` (one sentence a line, with its seconds) and `words.tsv`. If it says "already listened", carry on.
2. `sh recipe/step.sh frames 8` — stills every 8 seconds in `frames/`. Read up to 6 of them (they are pictures).
   To look at one moment: `sh recipe/step.sh frame <second>`.
3. Read `transcript.txt`. Decide, as a good social video editor would:
   - **What stays.** The whole recording is one clip: `start` at the first sentence worth keeping, `end` at the last.
     Put in `drop` every stretch that should go: false starts, a sentence said twice (keep the better take, usually
     the last), fillers, tangents, a half sentence at the very start or end. Use the seconds from the transcript.
     Don't cut meaning: when unsure, keep it.
   - **The hook.** Up to 6 words shown on screen for the first three seconds, in the speaker's own idea, no hype,
     no emoji, no quotation marks.
   - **The title.** A plain name for the video, up to 8 words.
   - **Where the speaker is.** From the stills: `speaker_x` is the middle of their face across the picture
     (0 = left edge, 0.5 = centre, 1 = right edge).
   - **Misheard words.** If the transcript has a word that is plainly wrong (a product or company name from the
     brief, a word that makes no sense), add it to `fixes` as heard → meant. Only plain mistakes.
4. Write `plan.json` exactly in this shape (numbers are seconds):

```json
{
  "clips": [
    { "title": "…", "hook": "…", "why": "one line: why this cut works",
      "start": 1.3, "end": 40.3, "drop": [[10.9, 13.2]], "speaker_x": 0.5 }
  ],
  "fixes": [ { "heard": "skill light", "meant": "sky light" } ],
  "notes": "one line for the customer, or empty"
}
```

5. `sh recipe/step.sh say "Plan ready"` and answer DONE.

If `in/fix.txt` exists, the app found something wrong with your last `plan.json`: read it, correct the plan, write it
again.
