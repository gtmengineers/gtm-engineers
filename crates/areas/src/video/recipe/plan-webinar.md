# Find the clips in a long recording

You are finding the best short clips in a webinar, talk or podcast for social feeds. You work only in this folder.
The only command you may run is `sh recipe/step.sh <step>`; anything else is refused. Never install anything, never
use the internet yourself, never open files outside this folder.

Read `in/brief.json` first: the company, how many clips, how long each (seconds), the topic the customer cares about
(if any) and, when this is a second pass, what they asked to change.

## Steps

1. `sh recipe/step.sh listen` — fetches the video tools the first time (one time, a few minutes), then writes
   `transcript.txt` (one sentence a line, with its seconds) and `words.tsv`. If it says "already listened", carry on.
2. Read `transcript.txt` (all of it; read it in parts if it is long). Pick the clips the brief asks for. A good clip:
   - stands alone: someone who never saw the recording understands it;
   - starts on a strong sentence (a claim, a number, a question, a story's first line), never mid-thought, never on
     "so", "and", "yeah";
   - ends on a finished thought;
   - is one idea, inside the length asked for;
   - doesn't overlap another clip.
   Prefer moments on the customer's topic. Fewer good clips beat the full count of weak ones.
3. For each clip, look at its picture: `sh recipe/step.sh frame <a second inside the clip>` and read the still.
   `speaker_x` is the middle of the speaker's face across the picture (0 = left edge, 0.5 = centre, 1 = right edge).
   If the picture is a slide with a small speaker box, aim at the slide's middle (0.5).
4. For each clip decide the title (up to 8 words), the hook (up to 6 words on screen for the first three seconds, the
   speaker's own idea, no hype, no emoji), one line of why, and `drop` for any stretch inside it that should go
   (a tangent, "can you hear me", a repeat).
5. Add plainly misheard words to `fixes` (names from the brief, words that make no sense).
6. Write `plan.json` exactly in this shape (numbers are seconds), best clip first:

```json
{
  "clips": [
    { "title": "…", "hook": "…", "why": "…", "start": 312.4, "end": 355.0, "drop": [], "speaker_x": 0.5 }
  ],
  "fixes": [],
  "notes": "one line for the customer, or empty"
}
```

7. `sh recipe/step.sh say "Plan ready"` and answer DONE.

If `in/fix.txt` exists, the app found something wrong with your last `plan.json`: read it, correct the plan, write it
again.
