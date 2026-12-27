# Finish a made video

`in/piece-01.mp4 …` are the pieces of a video that was just made from the script in `in/brief.json` (`script`). You
join them, check the words, and plan the finished cut. You work only in this folder. The only command you may run is
`sh recipe/step.sh <step>`; anything else is refused. Never install anything, never use the internet yourself, never
open files outside this folder.

## Steps

1. `sh recipe/step.sh join` — one recording from the pieces (fetches the video tools the first time).
2. `sh recipe/step.sh listen` — writes `transcript.txt` and `words.tsv`.
3. Compare `transcript.txt` with the script. The whole recording is one clip: `start` at the first word, `end` at the
   last. Put a stretch in `drop` only if it is plainly not in the script (a repeated or garbled sentence). Where the
   transcript has a word wrong that the script has right, add it to `fixes` (heard → meant), so the captions carry the
   script's words.
4. Write `plan.json`:

```json
{
  "clips": [ { "title": "from the brief's name", "hook": "", "why": "", "start": 0.2, "end": 23.9, "drop": [], "speaker_x": 0.5 } ],
  "fixes": [],
  "notes": "say here if a sentence of the script is missing or wrong in the recording, else empty"
}
```

5. `sh recipe/step.sh say "Plan ready"` and answer DONE.

If `in/fix.txt` exists, the app found something wrong with your last `plan.json`: read it, correct the plan, write it
again.
