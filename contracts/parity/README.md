# Side-by-side checks

`cargo xtask parity <group>` checks a group of ported actions and jobs against the chat-first app (`.pa-ref`):

1. starts the app (`cargo xtask pa up`, ports 3660 and 54391) unless it's running, and builds Rust's server;
2. runs `<group>/seed.sql` on the app's database: two identical companies, "Act A" and "Act B";
3. presses every button in `<group>/check.mjs` on Act A through the app and on Act B through Rust (port 3662). Jobs
   run on that side's worker only: the app's chat-first worker for Act A, Rust's (`WORKER_ONLY`) for Act B;
4. compares every answer, then every table the group lists, after masking fresh ids and times.

Exit 0 = no differences, 2 = differences (printed, and saved in `.dev/parity/<group>.txt` with the logs). Options:
`--keep` leaves the app running afterwards (it's stopped by default only if this command started it).

A group's `check.mjs` exports `presses(c)` (rows of `[who, action or path, body, "wait"?, method?]`; who is `o` the
owner, a key of `people`, or `x` signed out), `tables` (name → SQL with `$C` for the company), and optionally `people`,
`kinds` (job kinds to wait for), `rustTasks`, `mask(id, sql)`, `before(c, sql)`, `norm(text)`, and for the workers
`appWorker` ({ env, imports }: extra settings and `--import` modules for the app's worker) and `rustWorkerEnv`. A press
may carry a sixth element: extra request headers.
