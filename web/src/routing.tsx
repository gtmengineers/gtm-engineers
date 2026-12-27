import { Component, Fragment, Suspense, useEffect, useMemo, type ComponentType, type ReactNode } from 'react';
import { preloadScreens } from './lib/preload';
import { Navigate, Outlet, useLocation, useParams, ScrollRestoration } from 'react-router';
import { NavigationSignal } from './shims/navigation';
export type PageProps = {params: Record<string,string>; searchParams: Record<string,string | string[]>};
/** A page that breaks shows a way out, never a dead end. The
 *  error clears when the address changes, so the sidebar and Back work again. */
/** An address with nothing at it: a card with a way on, never bare text. */
export function NotFoundCard() { return <Broken title="Page not found" line="This address doesn't go anywhere." />; }
function Broken({ error, title = "This page didn't open", line = "Something went wrong on our side. Your work is saved." }: { error?: Error; title?: string; line?: string }) {
  const btn = "h-9 cursor-pointer rounded-full px-4 text-[14px] font-medium";
  return (
    <main role="alert" style={{ minHeight: "100dvh", display: "flex", alignItems: "center", justifyContent: "center", background: "var(--color-background-full, #f6f6f6)", fontFamily: "Inter, system-ui, sans-serif" }}>
      <div style={{ maxWidth: 420, padding: 24, borderRadius: 16, background: "#fff", boxShadow: "0 1px 3px rgba(0,0,0,.08)", display: "flex", flexDirection: "column", gap: 12 }}>
        <h1 style={{ fontSize: 17, fontWeight: 600, margin: 0 }}>{title}</h1>
        <p style={{ fontSize: 14, color: "#666", margin: 0 }} title={error?.message}>{line}</p>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          <button type="button" className={btn} style={{ background: "#1f6feb", color: "#fff", border: 0 }} onClick={() => { window.location.href = "/agent"; }}>Open Chief of staff</button>
          <button type="button" className={btn} style={{ background: "#fff", border: "1px solid #ddd" }} onClick={() => window.history.back()}>Go back</button>
          <button type="button" className={btn} style={{ background: "#fff", border: "1px solid #ddd" }} onClick={() => window.location.reload()}>Reload</button>
        </div>
      </div>
    </main>
  );
}
class NavigationBoundary extends Component<{children:ReactNode;at?:string;notFound?:ComponentType},{error:Error|null}> {
 state:{error:Error|null}={error:null};
 static getDerivedStateFromError(error:Error){return {error};}
 componentDidCatch(error:Error){if(!(error instanceof NavigationSignal))console.error("[page]",error);}
 componentDidUpdate(prev:{at?:string}){if(this.state.error&&prev.at!==this.props.at)this.setState({error:null});}
 render(){const e=this.state.error;if(e instanceof NavigationSignal)return e.destination ? <Navigate to={e.destination} replace={e.replace}/> : (this.props.notFound ? <this.props.notFound/> : <NotFoundCard/>);if(e)return <Broken error={e}/>;return this.props.children;}
}
/** Next hands pages their params as a promise (pages unwrap it with React's use()); some read them directly. Both work:
 *  an already-settled promise that also carries the keys. A plain object made use() throw (React #438: Chief of
 *  staff, playbooks, triggers and chats wouldn't open). */
function settled<T extends object>(v: T): T & Promise<T> {
  return Object.assign(Promise.resolve(v), v, { status: "fulfilled", value: v }) as T & Promise<T>;
}

export function PageRoute<P extends object>({component:Page,notFound}:{component:ComponentType<P>;notFound?:ComponentType}) {
 const location=useLocation(),raw=useParams();
 const props=useMemo(()=>{const params:Record<string,string>={};for(const [k,v] of Object.entries(raw))if(v!==undefined)params[k]=v;const searchParams:Record<string,string|string[]>={};for(const [k,v] of new URLSearchParams(location.search)){const old=searchParams[k];searchParams[k]=old===undefined?v:Array.isArray(old)?[...old,v]:[old,v];}return {params:settled(params),searchParams};},[raw,location.search]);
 // Desktop-app switching: the boundary and
 // Suspense stay mounted across navigations, so a click (a transition) keeps the current screen until the next is
 // ready instead of flashing a fallback; a new address still starts the page fresh (the key inside), and a caught
 // error clears when the address changes. Every screen's code is fetched once after the first paint.
 useEffect(()=>preloadScreens(location.pathname),[location.pathname]);
 return <NavigationBoundary at={location.key} notFound={notFound}><Suspense fallback={null}><Fragment key={location.pathname+location.search}><Page {...(props as unknown as P)}/></Fragment></Suspense></NavigationBoundary>;
}
export function LayoutRoute({component:Layout}:{component:ComponentType<{children:ReactNode}>}) {const at=useLocation().pathname;return <NavigationBoundary at={at}><Suspense fallback={null}><Layout><Outlet/></Layout></Suspense></NavigationBoundary>;}
export function RouterScroll(){return <ScrollRestoration/>;}
