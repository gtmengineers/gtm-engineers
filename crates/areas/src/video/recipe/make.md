# Make the clips

The customer approved the plan. The app has written the exact cuts and captions into `make/`. You make each clip with
the fixed command, look at the result, and fix the framing once if the speaker isn't in the picture.

You work only in this folder. The only command you may run is `sh recipe/step.sh <step>`; anything else is refused.
Never edit anything in `make/`. Never install anything, never use the internet yourself, never open files outside
this folder.

## Steps

`sh recipe/step.sh list` prints the clip numbers, one a line. For each number N, in order:

1. `sh recipe/step.sh cut N` — makes `out/clip-N.mp4` and `out/clip-N-check.jpg` (three stills: start, middle, end).
2. Read `out/clip-N-check.jpg`. Judge it as the customer would:
   - Is the speaker's face fully in the picture, roughly in the middle? If it is cut off or pushed to an edge, work
     out where the face is across the *original* picture (0 = left edge, 1 = right edge; `frames/` has stills of the
     original, or `sh recipe/step.sh frame <second>`) and run `sh recipe/step.sh reframe N <that number>` once.
     It makes the clip again. Don't reframe a clip that is fine, and never more than once.
   - Can the captions be read?
3. Say how it came out: `sh recipe/step.sh ok N ok` when it is good to show the customer, or
   `sh recipe/step.sh ok N <a short plain note of what is still wrong>` (for example
   `sh recipe/step.sh ok 2 speaker leaves the picture near the end`).

When every clip is done: `sh recipe/step.sh say "Clips ready"` and answer DONE.

If a `cut` stops with an error, try it once more; if it stops again, go on with the next clip.
