# Proxy decision parity

Regenerate from the repository root:

```sh
mkdir -p .dev/codex-home
env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/server/vectors/gen.mjs
```

The generator runs the original proxy.ts body with real NextRequest/NextResponse
through the reference installation's tsx. Only imports are replaced: Supabase
claims are a deterministic service boundary stub, and socket/fetch calls throw.
It neither verifies cookies nor contacts Supabase. Cookie labels represent the
verified-subject outcomes, including an invalid cookie. Session verification,
refresh cookies and transient-error 503 responses belong to the auth adapter;
they cannot be expressed by the four requested Decision variants.

JSON contains every input, decision, location, and whether Next's external matcher
would invoke middleware. The TSV is generated from those same rows for Rust's
dependency-free test reader (all rows, including direct calls excluded by matcher).
Policy::decide models the proxy body; a future request adapter must apply the
matcher separately, parse APP_URL into app_host, normalize URLs like NextRequest,
and attach x-lp-host for rewrites. Locations are origin-relative, preserving query
strings and Next's trailing slash behavior. No live gateway integration is added.
