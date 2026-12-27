# Browser screens

Vite + React 19 + React Router 7. The build uses the supplied installed dependencies and makes no API requests.

```sh
npm run build
```

The build checks browser/server separation, runs strict TypeScript, and writes `dist/`. No Next package or runtime is required. Next link/navigation/font imports resolve to local compatibility modules through both TypeScript and Vite aliases.

From the workspace root, regenerate routes and verify every source URL and layout without loading app code:

```sh
env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node web/scripts/routes.mjs
env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node web/scripts/verify-routes.mjs
```

The committed-to-disk `src/routes.gen.tsx` contains 190 lazy page imports under the original layouts. API routes and route handlers stay on the server. The source reference is read-only. The routing boundary supplies resolved params/searchParams to pages; redirects and not-found signals are handled inside React Router. Layouts and the shared store stay mounted while navigating their child pages. Scroll restoration honors links that opt out of scrolling.

Public build-time auth settings are `VITE_SUPABASE_URL`, `VITE_SUPABASE_ANON_KEY`, and `VITE_AUTH_GOOGLE`. See `TODO-6.4.md` for the four server-context placeholders and the local Supabase cookie adapter. Inter and Geist Mono use a font stylesheet link in `index.html`; their CSS variables are defined in `src/fonts.css`.

`src/pipeline/` contains only browser-safe presentation helpers and extracted type declarations needed by the screens, not the server engine. The shared landing-page renderer remains browser-safe so editor previews retain the original rendering behavior.

This run does not validate live API behavior, auth callbacks, or screenshot parity (6.8). No development server or browser was started. The optional Vite development command binds to `127.0.0.1:5174`; production hosting must serve `dist/index.html` for application URLs and forward `/api` to Rust.
