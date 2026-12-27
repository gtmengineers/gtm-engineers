// The hosted page's inline beacon. Pure string builder; lib/lp-render.ts puts it on live pages (served from the
// snapshot and the edge files alike).
//   1. On load: ONE view event `{p, v, h, w?, a?, id, r}` (batched on the server, views.ts).
//   2. Once, when the page is hidden (pagehide, or the tab going to the background): ONE depth event
//      `{p, v, a?, id, k:"d", s:[section ids seen, in the order seen], f:<furthest section id>,
//      b:1 when a booking link was clicked}`. Sections count as seen when they reach the upper two thirds of the
//      screen (IntersectionObserver, no scroll handler). No other request: nothing is sent while reading.
export type BeaconOpts = { url: string; pageId: string; versionId: string; holdout?: boolean; wouldBe?: string; account?: string };

/** Links that book a meeting: the page's own calendar section (#book) and the common scheduling tools. */
export const BOOKING_LINK = /calendly\.com|(^|\/\/|\.)cal\.com|meetings\.hubspot\.com|hubspot\.com\/meetings|savvycal\.com|chilipiper\.com|zcal\.co|tidycal\.com|#book$/i;

export function beaconScript(b: BeaconOpts): string {
  const J = JSON.stringify;
  const base = `p:${J(b.pageId)},v:${J(b.versionId)}${b.account ? `,a:${J(b.account)}` : ""},id:id`;
  return `<script>(function(){try{var m=document.cookie.match(/(?:^|; )lpvid=([^;]+)/),id=m?m[1]:Math.random().toString(36).slice(2)+Date.now().toString(36);if(!m)document.cookie="lpvid="+id+";path=/;max-age=31536000;samesite=lax";`
    + `var U=${J(b.url)},S=function(o){var d=JSON.stringify(o);navigator.sendBeacon?navigator.sendBeacon(U,d):fetch(U,{method:"POST",body:d,keepalive:true})};`
    + `S({p:${J(b.pageId)},v:${J(b.versionId)},h:${b.holdout ? 1 : 0}${b.wouldBe ? `,w:${J(b.wouldBe)}` : ""}${b.account ? `,a:${J(b.account)}` : ""},id:id,r:document.referrer.slice(0,200)});`
    + `var E=[].slice.call(document.querySelectorAll("[data-sid]")),seen={},o=[],far=-1,bk=0,done=0;`
    + `if("IntersectionObserver"in window){var io=new IntersectionObserver(function(es){es.forEach(function(x){if(!x.isIntersecting)return;var i=E.indexOf(x.target),s=x.target.getAttribute("data-sid");if(!seen[s]){seen[s]=1;o.push(s)}if(i>far)far=i;io.unobserve(x.target)})},{rootMargin:"0px 0px -33% 0px"});E.forEach(function(e){io.observe(e)})}`
    + `document.addEventListener("click",function(e){var a=e.target&&e.target.closest?e.target.closest("a"):null;if(a&&(${BOOKING_LINK.toString()}.test(a.getAttribute("href")||"")||a.closest("#book")))bk=1},true);`
    + `var H=function(){if(done||(!o.length&&!bk))return;done=1;S({${base},k:"d",s:o.slice(0,40),f:far>=0?E[far].getAttribute("data-sid"):null,b:bk})};`
    + `addEventListener("pagehide",H);document.addEventListener("visibilitychange",function(){if(document.visibilityState==="hidden")H()})`
    + `}catch(e){}})()</script>`;
}
