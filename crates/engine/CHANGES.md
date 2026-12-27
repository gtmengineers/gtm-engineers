# Intentional differences from Node

- Node evaluates formulas and code as JavaScript; Rust uses a bounded expression evaluator and return-expression code subset; unsupported syntax or oversized/deep expressions changes errors and stored cell status/value.
- Node resolves configured connections; Rust models mock company search and decision makers as client operations with a fixed 1,000-call monthly cap; live data uses the injected managed provider client. Configured client connections (including CRM lists) are not implemented in this crate.
- Node separately checks cache, calls providers and writes accounting; Rust serializes workspace data calls and commits cache, calls and ledger atomically; concurrent misses produce fewer paid calls and stored accounting rows.
- Node can process duplicate cell deliveries independently; Rust locks cells and commits results and run counters together; redeliveries do not repeat calls, history or completion increments.
- Node posts a fresh report message per invocation; Rust serializes report posting per run and deduplicates by a run_id field in report content; report content gains run_id and duplicate message rows disappear.
- Node appends email fallback steps by reading and replacing column configuration; Rust appends within SQL; ordinary responses/rows match, concurrent configuration edits are retained.
- Node memoizes lookup operations in an unbounded process Map; Rust constructs operation values on demand; no response or stored row changes.
- Node has unbounded list queries; Rust bounds column lists at 10,000 and row scans at 1,000,000 (table lists also clamp requested limits); responses or processed rows can be truncated above those bounds.
- Node uses ambient time; Rust accepts an injected clock for execution and mock data calls; ordinary responses/rows match, tests can pin timestamps and dated mock values.
- Live providers are explicitly injected; no credentials are discovered from environment variables or files. API steps pin validated DNS addresses, disable redirects, cap responses at 2 MiB and time out after 20 seconds.
