// next/dynamic for the Vite build: a lazily loaded component with Next's `loading` fallback. The loader may resolve
// to the component itself (`.then((m) => m.X)`) or to a module with a default export. Its code is fetched in the
// background after the first screen (lib/preload.ts), so it renders at once when it's needed.
import { Suspense, type ComponentType, type ReactNode } from "react";
import { preloadable } from "@/lib/preload";

type Loaded<P> = ComponentType<P> | { default: ComponentType<P> };
type Options = { loading?: () => ReactNode; ssr?: boolean };

export default function dynamic<P extends object>(load: () => Promise<Loaded<P>>, opts: Options = {}): ComponentType<P> {
  const Lazy = preloadable<P>(async () => { const m = await load(); return "default" in (m as object) ? (m as { default: ComponentType<P> }) : { default: m as ComponentType<P> }; });
  function Dynamic(props: P) { return <Suspense fallback={opts.loading?.() ?? null}><Lazy {...props} /></Suspense>; }
  return Dynamic;
}
