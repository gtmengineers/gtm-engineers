// Run from repo root: env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/server/vectors/gen.mjs
// Execute the original proxy body verbatim; replace only imports and the claims service.
import {readFileSync, writeFileSync, unlinkSync} from 'node:fs';
import {resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
const root=process.cwd(), dir=resolve(root,'crates/server/vectors');
if(process.env.HOME!==resolve(root,'.dev/codex-home') || Object.keys(process.env).some(k=>!['PATH','HOME','PWD','SHLVL','_','__CF_USER_TEXT_ENCODING'].includes(k))) throw Error('Use the documented env -i invocation');
const source=readFileSync('.oss-ref/proxy.ts','utf8').replace(/^import .*;\r?\n/gm,'');
const worker=resolve(dir,'.proxy-worker.mts');
const program=`
import net from 'node:net';
import {NextRequest, NextResponse} from '${root}/.oss-ref/node_modules/next/server.js';
net.Socket.prototype.connect=function(){throw Error('Network forbidden')};
globalThis.fetch=async()=>{throw Error('Fetch forbidden')};
let subject=null;
const createServerClient=()=>({auth:{getClaims:async()=>({data:{claims:subject===null?null:{sub:subject}},error:null})}});
const authFetch=globalThis.fetch;
const transientAuthError=()=>false;
${source}
const rows=[];
function csv(file){return ${JSON.stringify(root)} && readFileSync(file,'utf8').trim().split(/\\r?\\n/).slice(1).map(l=>l.split(','));}
import {readFileSync} from 'node:fs';
const paths=new Set(['/','/home','/api','/api/','/signinX','/auth','/lp','/lp/a','/lp-host','/lp-site/','/guides/test','/guides/A','/api/abm/providers/hook/a','/connect/linkedin/a','/api/connect/linkedin/a/done','/api/lp/share/a/b.png','/a/a/b','/.well-known/oauth-protected-resource/','/_next/static/a.js','/favicon.ico','/logos/a','/private?x=a%20b&y=1', '/%73ignin','/private/../home','/é雪', '/private?next=!()*~'] );
for(const r of csv('${root}/contracts/routes.csv'))paths.add(r[0].replace(/\\[.*?\\]/g,'sample-id'));
for(const r of csv('${root}/contracts/pages.csv'))paths.add(r[1]);
const scenarios=[['app.example',' WWW.Example, extra.example ',true,'app.example'],['app.example','',true,'customer.example:8080'],['app.example','',false,'app.example'],['','',true,'customer.example'],['app.example','',true,'www.app.example'],['app.example','extra.example',true,'EXTRA.EXAMPLE:99'],['app.example','',true,'10.20.30.40:1'],['app.example','',true,'[::1]:99'],['app.example','',true,'service.internal'],['app.example','',true,'dotless']];
for(const [i,p] of [...paths].entries()){
 const variants=i<30?[p,p+'/',p+'?q=a%2Fb']: [p];
 for(const path of variants)for(const cookie of ['', 'session=valid','session=invalid']){
 const scenariosHere=i<30?scenarios:[scenarios[0],scenarios[1]];
 for(const [app,own,live,host] of scenariosHere){
 process.env.APP_URL=app?'https://'+app:'invalid';process.env.OWN_HOSTS=own;
 process.env.NEXT_PUBLIC_SUPABASE_URL=live?'http://127.0.0.1':'';process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY=live?'fixture':'';
 subject=cookie==='session=valid'?'user':null;
 const method=i%2?'POST':'GET';
 const req=new NextRequest('http://127.0.0.1'+path,{method,headers:{host,cookie}});
 // Next's matcher runs outside proxy(); record only requests matched by that config.
 const matches=new RegExp('^'+config.matcher[0]+'$').test(req.nextUrl.pathname);
 const res=await proxy(req);
 let decision='Allow',location='';
 if(res.headers.has('x-middleware-rewrite')){decision='Rewrite';location=new URL(res.headers.get('x-middleware-rewrite')).pathname+new URL(res.headers.get('x-middleware-rewrite')).search;}
 else if(res.status===401)decision='Deny401';
 else if(res.headers.has('location')){decision='RedirectSignin';const u=new URL(res.headers.get('location'));location=u.pathname+u.search;}
 rows.push({app,own,live,method,host,path:req.nextUrl.pathname+req.nextUrl.search,cookie,matches,decision,location});
 }
 }
}
console.log(JSON.stringify(rows,null,2));
`;
try{
 writeFileSync(worker,program);
 const options={cwd:root,env:{PATH:process.env.PATH,HOME:process.env.HOME},encoding:'utf8',maxBuffer:32*1024*1024};
 let run=spawnSync(process.execPath,[resolve(root,'.oss-ref/node_modules/.bin/tsx'),worker],options);
 if(run.status!==0 && /listen EPERM/.test(run.stderr))run=spawnSync(process.execPath,['--import',resolve(root,'.oss-ref/node_modules/tsx/dist/loader.mjs'),worker],options);
 if(run.status!==0)throw Error(run.stderr);
 const rows=JSON.parse(run.stdout);
 writeFileSync(resolve(dir,'golden.json'),JSON.stringify(rows,null,2)+'\n');
 writeFileSync(resolve(dir,'golden.tsv'),rows.map(r=>[r.app,r.own,r.live,r.method,r.host,r.path,r.cookie,r.decision,r.location].join('\t')).join('\n')+'\n');
 console.log('Recorded '+rows.length+' proxy decisions');
}finally{unlinkSync(worker);}
