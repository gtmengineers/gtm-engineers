import { useMemo, useSyncExternalStore } from 'react';
import { useNavigate, useLocation, useParams as routerParams } from 'react-router';
export class ReadonlyURLSearchParams extends URLSearchParams {
 append(): never { throw new TypeError('ReadonlyURLSearchParams'); }
 delete(): never { throw new TypeError('ReadonlyURLSearchParams'); }
 set(): never { throw new TypeError('ReadonlyURLSearchParams'); }
 sort(): never { throw new TypeError('ReadonlyURLSearchParams'); }
}
export function useRouter() {
 const navigate=useNavigate();
 return useMemo(()=>({push:(href:string,options?:{scroll?:boolean})=>navigate(href,{preventScrollReset:options?.scroll===false}),replace:(href:string,options?:{scroll?:boolean})=>navigate(href,{replace:true,preventScrollReset:options?.scroll===false}),back:()=>navigate(-1),forward:()=>navigate(1),refresh:()=>window.location.reload(),prefetch:async(_href:string)=>{}}),[navigate]);
}
export function usePathname(){return useLocation().pathname;}
// Next.js keeps useSearchParams in step with the page's own history.pushState/replaceState calls (the agent frame
// keeps what's open in the address that way); React Router doesn't see them. So both are watched here.
const HISTORY_EVENT='gtm-history';
let patched=false;
function watchHistory(){
 if(patched||typeof window==='undefined')return; patched=true;
 for(const k of ['pushState','replaceState'] as const){const orig=window.history[k].bind(window.history);window.history[k]=(...a:Parameters<History['pushState']>)=>{orig(...a);window.dispatchEvent(new Event(HISTORY_EVENT));};}
}
function subscribe(f:()=>void){watchHistory();window.addEventListener(HISTORY_EVENT,f);window.addEventListener('popstate',f);return()=>{window.removeEventListener(HISTORY_EVENT,f);window.removeEventListener('popstate',f);};}
export function useSearchParams(){useLocation();const search=useSyncExternalStore(subscribe,()=>window.location.search,()=>'');return useMemo(()=>new ReadonlyURLSearchParams(search),[search]);}
export function useParams<T extends Record<string,string | string[]> = Record<string,string>>(): T {return routerParams() as T;}
export class NavigationSignal extends Error { constructor(public destination: string | null,public replace=true){super(destination ?? 'Not found');} }
export function redirect(href:string): never {throw new NavigationSignal(href);}
export function notFound(): never {throw new NavigationSignal(null);}
