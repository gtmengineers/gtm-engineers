import { NavigationSignal } from 'next/navigation';
import { createRoot } from 'react-dom/client';
import { createBrowserRouter, RouterProvider } from 'react-router';
import { routes } from './routes.gen';
import './fonts/fonts.css';
import './fonts.css';
import { initI18n } from './lib/i18n';
import { I18nRoot } from './lib/i18n/root';
import { SaveStatus } from './components/save-status';
const router=createBrowserRouter(routes);
// Leaving the page (a reload, a full-page redirect, closing the window) cancels requests still on their way: WebKit
// rejects each with "TypeError: Load failed" (Chrome: "Failed to fetch"). Those aren't errors of the page being left, so
// they aren't reported as unhandled. A failed request while the page stays is still reported (and still shown).
let leaving = false;
// A read from our own server that fails at the network level ("Load failed": a kept-alive connection the browser
// reused just as it closed, a request caught by a busy moment) is tried twice more before it counts as failed. Only
// reads (GET/HEAD) to this app: a send is never repeated behind the person's back, and a cancelled one stays cancelled.
const plainFetch = window.fetch.bind(window);
window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
  const req = input instanceof Request ? input : null;
  const method = (init?.method ?? req?.method ?? 'GET').toUpperCase();
  const url = new URL(req ? req.url : String(input), location.href);
  const signal = init?.signal ?? req?.signal;
  if ((method !== 'GET' && method !== 'HEAD') || url.origin !== location.origin) return plainFetch(input, init);
  for (let tries = 0; ; tries++) {
    try {
      return await plainFetch(req && tries ? req.clone() : input, init);
    } catch (e) {
      if (tries >= 2 || leaving || signal?.aborted || !(e instanceof TypeError)) throw e;
      await new Promise((r) => setTimeout(r, 250 * 3 ** tries)); /* ui-timer: wait before trying the read again */
    }
  }
};
addEventListener('beforeunload', () => { leaving = true; });
addEventListener('pagehide', () => { leaving = true; });
addEventListener('pageshow', () => { leaving = false; });
addEventListener('unhandledrejection', (e) => {
  const r = e.reason as unknown;
  if (leaving && r instanceof TypeError && /Load failed|Failed to fetch|NetworkError|network connection was lost|cancelled/i.test(r.message)) e.preventDefault();
});
// The saved (or the Mac's) language loads before the first frame, so nothing flashes in English first.
void initI18n().catch(() => undefined).then(() =>
// A redirect() or notFound() is a NavigationSignal the router handles: not an error worth logging.
createRoot(document.getElementById('root')!, {
  onCaughtError(error, info) {
    if (error instanceof NavigationSignal) return;
    console.error(error, info.componentStack);
  },
}).render(<I18nRoot><RouterProvider router={router}/><SaveStatus/></I18nRoot>));
