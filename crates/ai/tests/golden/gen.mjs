// Run from repo root with: env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/ai/tests/golden/gen.mjs
// Transpile actual frozen sources in memory. All imports are allowlisted stubs; fetch cannot reach a network.
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { createHash } from 'node:crypto';
const require = createRequire(import.meta.url);
const ts = require('../../../../.oss-ref/node_modules/typescript');
const records = [];
let mock = false;
const h = s => parseInt(createHash('sha256').update(s).digest('hex').slice(0,8),16);
function load(path, imports = {}) {
  const source = readFileSync(path,'utf8');
  const code = ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;
  const module = {exports:{}};
  new Function('require','module','exports',code)(name => { if (!(name in imports)) throw Error(`Blocked import ${name}`); return imports[name]; },module,module.exports);
  return module.exports;
}
process.env.AI_API_KEY = 'fake-golden-key';
process.env.AI_MODEL = 'main'; process.env.AI_MODEL_FAST = 'fast';
globalThis.fetch = async (url,init) => {
  records.push({kind:'chat',body:JSON.parse(init.body)});
  return new Response(JSON.stringify({model:'main',choices:[{message:{content:'ok'},finish_reason:'stop'}]}));
};
const chat = load('.oss-ref/pipeline/ai/chat.ts');
await chat.complete('Hi',{system:'Brief'});
await chat.complete('Short',{fast:true});
await chat.chat([{role:'user',content:'Tool'}],{tools:[{type:'function',function:{name:'lookup',description:'Lookup',parameters:{type:'object'}}}],maxTokens:128,temperature:0,json:true});
await chat.chat([{role:'assistant',content:null,tool_calls:[{id:'t1',type:'function',function:{name:'lookup',arguments:'{}'}}]},{role:'tool',tool_call_id:'t1',content:'result'}],{tools:[],maxTokens:0});
await chat.see('Picture',[new Uint8Array([0x89,0x50,0x4e,0x47,1,2,3])]);
const ai = load('.oss-ref/pipeline/engine/ai.ts',{
  './providers/mock':{h}, './registry':{isMock:()=>mock},
  './providers/treg':{tregCall:async(endpoint,body,opts)=>{records.push({kind:'judge',endpoint,body,opts}); return {status:200,body:{answer:'Research answer',model:'typesafe/jev-1.13',answers:{fit:{noul:0.8},route:{choice:'keep'}}},costUsd:0.012};}},
  '../agent/cli':{writer:()=> 'mock',cliTurn:()=>{throw Error('Blocked CLI');}}
});
const context={company:'A & <B>',employees:40,nested:{x:1}};
await ai.judge('Fit?',context,0.7,0.3,'ws');
await ai.classify('Route?',['keep','drop'],context,'ws');
await ai.research('What does acme.com sell?',{category:'One of: a, b, c',fit:'Fit?'},'ws');
mock = true;
const researchMocks=[];
for(const question of ['What does acme.com sell?','News for ACME.IO','Anything new?']){
 for(const fields of [null,{category:'One of: a, b, c',fit:'Fit?'}]) researchMocks.push({question,fields,entries:fields&&Object.entries(fields),result:await ai.research(question,fields,'ws')});
}
const mocks=[];
for(const context of [{},{first_name:'Ana',company:'Acme'},{contact:'Sam Smith',company:'Acme',hiring:{title:'CFO'}},{new_company:'Next'},{referred_by:'bob@example.com'},{circle_back:true},{about:'acme.com sells tools.'},{report:{signals:[{text:'Launched a tool (2026).'}],gaps:{text:'Missing pricing.'}}},{report:{}},{headline:'Student recruiter'},{is_agency:true},{employees:5},{employees:200},{company:'<&é>',about:{summary:'Has a new office.'}}]){
 mocks.push({context,entries:Object.entries(context),write:await ai.writeOrExtract('Write',null,context),judge:await ai.judge('Fit?',context,0.7,0.3,'ws'),classify:await ai.classify('Route?',['keep','drop'],context,'ws')});
}
writeFileSync(new URL('cases.json',import.meta.url),JSON.stringify({records,mocks,researchMocks},null,2)+'\n');
console.log(`Captured ${records.length} real Node request bodies and ${mocks.length} mock cases; no network or CLI.`);
