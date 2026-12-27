"use client";
import { createClient, type SupabaseClient } from '@supabase/supabase-js';
import { supabaseEnv } from './env';
let client: SupabaseClient | null = null;
// Cookie storage compatible with @supabase/ssr's base64url session encoding and chunk names.
const encode = (value: string) => 'base64-' + btoa(String.fromCharCode(...new TextEncoder().encode(value))).replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
const decode = (value: string) => value.startsWith('base64-') ? new TextDecoder().decode(Uint8Array.from(atob(value.slice(7).replaceAll('-','+').replaceAll('_','/')),c=>c.charCodeAt(0))) : value;
const cookieStorage = {
 getItem(key: string) {
  const cookies=new Map(document.cookie.split(';').map(c=>{const i=c.indexOf('=');return [c.slice(0,i).trim(),decodeURIComponent(c.slice(i+1))];}));
  let value=cookies.get(key) ?? '';
  if (!value) for(let i=0;cookies.has(`${key}.${i}`);i++)value+=cookies.get(`${key}.${i}`);
  return value ? decode(value) : null;
 },
 setItem(key: string,value: string){
  this.removeItem(key);
  const encoded=encode(value),chunks=encoded.match(/.{1,3000}/g) ?? [];
  chunks.forEach((chunk,i)=>{document.cookie=`${chunks.length===1?key:`${key}.${i}`}=${encodeURIComponent(chunk)}; Path=/; Max-Age=34560000; SameSite=Lax${location.protocol==='https:'?'; Secure':''}`;});
 },
 removeItem(key: string){for(const c of document.cookie.split(';')){const name=c.slice(0,c.indexOf('=')).trim();if(name===key||name.startsWith(`${key}.`))document.cookie=`${name}=; Path=/; Max-Age=0; SameSite=Lax`;}}
};
export function supabaseBrowser(){
 const env=supabaseEnv();if(!env)return null;
 return client ??= createClient(env.url,env.anon,{auth:{autoRefreshToken:false,detectSessionInUrl:false,flowType:'pkce',storage:cookieStorage}});
}
