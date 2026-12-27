// Run from repository root:
// The CLI may require an IPC socket; this file also registers its in-process CJS loader.
// CLI:
// env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node .oss-ref/node_modules/.bin/tsx crates/core/vectors/gen.mjs
// IPC-free fallback used in restricted sandboxes:
// env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/core/vectors/gen.mjs
import { createRequire } from 'node:module';
import { writeFileSync, readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const require=createRequire(import.meta.url);
require('../../../.oss-ref/node_modules/tsx/dist/cjs/index.cjs');
const money=require('../../../.oss-ref/lib/money.ts');
const dates=require('../../../.oss-ref/lib/dates.ts');
const countries=require('../../../.oss-ref/lib/countries.ts');
const {jobTitle}=require('../../../.oss-ref/lib/job-title.ts');
const {uid}=require('../../../.oss-ref/lib/uid.ts');
const save=(n,v)=>writeFileSync(fileURLToPath(new URL(`${n}.json`,import.meta.url)),JSON.stringify(v,null,2)+'\n');
let state=1234567;const random=()=>((state=(Math.imul(state,1664525)+1013904223)>>>0)/2**32);
const amounts=[0,-0,1,-1,1.005,1.015,0.125,0.145,0.375,0.625,0.875,0.1,0.09999,0.00000001,1e20,1e30,-1e30,...Array.from({length:350},()=> (random()-.5)*10**Math.floor(random()*15-7))];
save('money',amounts.flatMap(input=>['money','cents','about'].map(fn=>({fn,input,per:random()<.5?'row':'',output:money[fn](input,'')}))).map(v=>({...v,output:money[v.fn](v.input,v.per)})));
const nonfinite=['NaN','Infinity','-Infinity'].flatMap(input=>['money','cents','about'].map(fn=>({fn,input,per:'row',output:money[fn](Number(input),'row')})));
const moneyPath=fileURLToPath(new URL('money.json',import.meta.url));
save('money',[...JSON.parse(readFileSync(moneyPath,'utf8')),...nonfinite]);
const strings=['','  ','éÉ 🦀','\ufeffcto\ufeff','sales\u0085and\u0085marketing','CEO and Founder','head OF operations','McKinsey iOS SaaS','vp of sales','foo-bar & the CTO',...Array.from({length:350},()=>Array.from({length:1+Math.floor(random()*9)},()=>['the','and','AI','sAles','SALES','revops','of','école','\n CTO\t','123','&'][Math.floor(random()*11)]).join(' '))];
save('job-title',strings.map(input=>({input,output:jobTitle(input)})));
const cs=['','USA','u.s.','u.s.a.','america','United States of America','UK','Great Britain','england','britain','ß','🦀',...countries.COUNTRIES.flatMap(([c,n])=>[c,c.toUpperCase(),n,`  ${n.toUpperCase()} `]),...strings];
save('countries',cs.map(input=>({input,code:countries.countryCode(input),name:countries.countryName(input)})));
const ds=['','invalid','2026-03-08','2026-03-08T02:30:00','2026-11-01T01:30:00','2026-01-01T00:00:00Z','2000-02-29T12:00:00Z',1e20,-1e20,'2026-11-01T05:30:00Z','2026-11-01T06:30:00Z','2026-03-08T06:59:59Z','2026-03-08T07:00:00Z',...Array.from({length:320},()=>Math.trunc((random()-.5)*4e12))];
const rows=[];for(const zone of ['UTC','America/New_York']){process.env.TZ=zone;for(const input of ds)for(const fn of ['fmtDay','fmtDate','fmtWeekday','fmtTime','fmtDayTime','fmtWeekdayTime']) { for (const utc of [false,true]) { const year=fn==='fmtDay'; rows.push({input,zone,fn,utc,year,output:dates[fn](input,{utc,year})}); } }}
for(const input of [...strings,'0:00','00:99','23:59','24:00',' 9:05 ',...Array.from({length:240},(_,i)=>`${i%30}:${String(i%100).padStart(2,'0')}`)]) rows.push({input,fn:'fmtClock',output:dates.fmtClock(input)});
for(let input=-30;input<270;input++)rows.push({input,fn:'fmtHour',output:dates.fmtHour(input)});
save('dates',rows);
Math.random=random;
save('uid',Array.from({length:350},()=>{const output=uid();return {length:output.length,alphabet:/^[0-9a-z]*$/.test(output)}}));
save('country-list',countries.COUNTRIES);

const root=fileURLToPath(new URL('../../../',import.meta.url));
const inventory=new Map();
function scan(path) {
  for(const item of readdirSync(root+path,{withFileTypes:true})) {
    const file=path+'/'+item.name;
    if(item.isDirectory()) {if(!['node_modules','.git','e2e','test','tests','__tests__'].includes(item.name))scan(file);continue;}
    if(!/\.(tsx?|jsx?)$/.test(file) || /^(e2e|test)/.test(item.name) || /\.(check|test|spec)\./.test(item.name) || file.endsWith('/ops/query-plans.ts'))continue;
    for(const match of readFileSync(root+file,'utf8').matchAll(/process\.env\.([A-Z][A-Z_0-9]*)/g)) {
      const sources=inventory.get(match[1])??new Set();sources.add(file);inventory.set(match[1],sources);
    }
  }
}
for(const dir of ['app','lib','pipeline'])scan('.oss-ref/'+dir);
for(const match of readFileSync(root+'.oss-ref/proxy.ts','utf8').matchAll(/process\.env\.([A-Z][A-Z_0-9]*)/g)) {const sources=inventory.get(match[1])??new Set();sources.add('.oss-ref/proxy.ts');inventory.set(match[1],sources);}
save('env-inventory',Object.fromEntries([...inventory].sort(([a],[b])=>a.localeCompare(b)).map(([n,s])=>[n,[...s].sort()])));
