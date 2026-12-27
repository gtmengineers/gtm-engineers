// Run from repository root:
// env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/auth/vectors/gen.mjs
// Extract actual TS declarations with the TypeScript AST, retaining their bodies verbatim.
// No application import is evaluated: DB/provider imports are intentionally unreachable.
import { readFileSync, writeFileSync, unlinkSync, mkdirSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
const dir = dirname(fileURLToPath(import.meta.url));
const root = resolve(dir, '../../..');
const home = resolve(root, '.dev/codex-home');
mkdirSync(home, { recursive: true });
if (process.env.HOME !== home || Object.keys(process.env).some(k => !['PATH','HOME','PWD','SHLVL','_','__CF_USER_TEXT_ENCODING'].includes(k))) {
  throw Error('Run with env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/auth/vectors/gen.mjs');
}
const require = createRequire(resolve(root, '.oss-ref/package.json'));
const ts = require('typescript');
function declarations(path, names) {
  const text = readFileSync(resolve(root, '.oss-ref', path), 'utf8');
  const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true);
  return names.map(name => {
    for (const statement of source.statements) {
      if (statement.name?.text === name) return statement.getText(source).replace(/^export /, '');
      if (ts.isVariableStatement(statement)) {
        const declaration = statement.declarationList.declarations.find(d => d.name.getText(source) === name);
        if (declaration) return `${statement.declarationList.flags & ts.NodeFlags.Const ? "const" : "let"} ${declaration.getText(source)};`;
      }
    }
    throw Error(`Missing actual TS declaration ${path}:${name}`);
  }).join('\n');
}
function hashExpression(path, line) {
  const text = readFileSync(resolve(root, '.oss-ref', path), 'utf8');
  const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true);
  const matches = [];
  function visit(node) {
    if (ts.isCallExpression(node) && source.getLineAndCharacterOfPosition(node.getStart(source)).line === line - 1
        && /^(crypto\.)?createHash\(/.test(node.getText(source))) matches.push(node.getText(source));
    ts.forEachChild(node, visit);
  }
  visit(source);
  if (!matches.length) throw Error(`Missing hash expression ${path}:${line}`);
  return matches.sort((a,b)=>b.length-a.length)[0];
}
const unit = (name, file, names, result) => `const ${name} = (() => { ${declarations(file,names)}; return ${result}; })();`;
const program = `
import crypto, {createHash,createHmac,randomBytes,timingSafeEqual} from 'node:crypto';
import net from 'node:net';
import { AwsClient } from '${resolve(root,'.oss-ref/node_modules/aws4fetch/dist/aws4fetch.esm.js')}';
import {syncBuiltinESMExports} from 'node:module';
net.Socket.prototype.connect = function() { throw Error('Vector generation forbids networking'); };
globalThis.fetch = async () => { throw Error('Vector generation forbids fetch'); };
process.env.ABM_TAG_SECRET='test-salt-0001-long';
process.env.ABM_SECRET_KEY='test-salt-0001';
process.env.SHARED_SALT='test-salt-0001';
process.env.GEN_KEYS_SECRET='test-salt-0001';
process.env.X_TOKEN_KEY='test-salt-0001';
${unit('access','pipeline/access.ts',['hashToken','newToken'],'{hashToken,newToken}')}
${unit('api','pipeline/outbound/apikeys.ts',['hash','createKey'],'{hash,createKey}')}
${unit('oauth','pipeline/agent-access/oauth.ts',['sha','token','s256'],'{sha,token,s256}')}
${unit('shared','pipeline/outbound/shared.ts',['salt','hx','whoOf'],'{whoOf}')}
${unit('tag','pipeline/abm/tag.ts',['secret','ipHash','sign','signedTokenId'],'{secret,ipHash,sign,signedTokenId}')}
${unit('site','pipeline/abm-lp/site.ts',['sig','editToken','readEditToken'],'{editToken,readEditToken}')}
${unit('proof','pipeline/abm-lp/proof.ts',['sig','readerPath'],'{readerPath}')}
${unit('abm','pipeline/abm/util.ts',['b64url','key','seal','unseal'],'{key,seal,unseal}')}
${unit('gen','pipeline/ads/keys.ts',['live','secret','b64','seal','unseal'],'{secret,seal,unseal}')}
${unit('meta','pipeline/meta/publish.ts',['live','secret','seal','unseal'],'{secret,seal,unseal}')}
${unit('x','pipeline/imports/x-bookmarks.ts',['b64url','tokenKey','seal','open'],'{tokenKey,seal,open}')}
${unit('linkedin','pipeline/connections/linkedin-people.ts',['hashOf'],'{hashOf}')}
${unit('files','pipeline/files.ts',['env','r2Ready','client','r2','objUrl','signedUrl'],'{signedUrl}')}
${unit('wh','pipeline/wh/store.ts',['stable','dimsKey','hashOf'],'{stable,dimsKey,hashOf}')}
${unit('cache','pipeline/engine/cache.ts',['stable','cacheKey'],'{stable,cacheKey}')}
${unit('campaign','pipeline/abm/linkedin/campaigns.ts',['hashOf'],'{hashOf}')}
${unit('creative','pipeline/abm-flow/linkedin.ts',['hash'],'{hash}')}
${unit('share','pipeline/abm-lp/share.ts',['LOOK','hashOf'],'{hashOf}')}
${unit('revision','pipeline/abm-lp/make.ts',['revOf'],'{revOf}')}
${unit('edge','pipeline/abm-lp/edge.ts',['tokenKey','versionFile','heldFile'],'{tokenKey,versionFile,heldFile}')}
${unit('workerEdge','cloudflare/pages/src/index.ts',['sha'],'{sha}')}
${unit('page','pipeline/site/read.ts',['hash'],'{hash}')}
${unit('keyword','pipeline/search/keywords.ts',['hid'],'{hid}')}
${unit('research','pipeline/search/competitor-research.ts',['hid'],'{hid}')}
${unit('social','pipeline/social/linkedin-research.ts',['hid'],'{hid}')}
${unit('plan','pipeline/outbound/listplan.ts',['sid'],'{sid}')}
${unit('step','pipeline/outbound/liststeps.ts',['sid'],'{sid}')}
${unit('sender','pipeline/outbound/sender/instantly.ts',['eventKey'],'{eventKey}')}
${unit('contact','pipeline/meta/capi.ts',['sha'],'{sha}')}
${unit('journalist','pipeline/pr/journalists.ts',['sha'],'{sha}')}
const secret=tag.secret;
const entropy=Buffer.from(Array.from({length:48},(_,i)=>i));
// Replace only entropy, not the actual application functions or encodings.
crypto.randomBytes=(size)=>Buffer.from(entropy.subarray(0,size));
syncBuiltinESMExports();
const inserted=[];
async function one(sql, params) { inserted.push({sql,params}); return {id:'test-id'}; }
const inputs=['','test-salt-0001','é雪😀','a.b|c',' x\\n'];
const hashes=inputs.map(input=>({input,hash:access.hashToken(input),oauth:oauth.sha(input),api:api.hash(input),linkedin:linkedin.hashOf(input),pkce:oauth.s256(input)}));
const apiKey=await api.createKey('ws',{name:'test',role:'edit'},'tester');
const now=1700000000123;
const edit=site.editToken('ws','page',now);
const account='id12345678901.'+tag.sign('id12345678901','ws');
const payload={state:'é雪😀',companyId:'ws',at:now};
const sealed=abm.seal(payload);
if(JSON.stringify(abm.unseal(sealed))!==JSON.stringify(payload))throw Error('Node seal roundtrip');
const seals = [];
for (const [name, impl, plain, json] of [
 ['abm',abm,payload,true], ['x',x,payload,true],
 ['gen',gen,'raw é雪😀 . secret',false], ['meta',meta,'raw é雪😀 . secret',false],
 ['gen',gen,'',false], ['abm',abm,null,true]
]) {
 const sealed=impl.seal(plain);
 const opened=(impl.unseal || impl.open)(sealed);
 if(JSON.stringify(opened)!==JSON.stringify(plain)) throw Error('seal roundtrip '+name);
 seals.push({name,plaintext:json?JSON.stringify(plain):plain,sealed});
}
const RealDate=Date;
globalThis.Date=class extends RealDate { constructor(...args) { super(...(args.length?args:[1700000000123])); } };
Object.assign(process.env,{R2_ACCOUNT_ID:'vector-account',R2_BUCKET:'vector-bucket',R2_ACCESS_KEY_ID:'TESTACCESS',R2_SECRET_ACCESS_KEY:'test-only-secret'});
const assets=[];
for(const key of ['assets/ws/image.png', 'assets/é雪/a b+!()*~.png', 'assets/a%2Fb.pdf']) assets.push({key,url:await files.signedUrl(key)});
const content=[];
function row(format,input,expected) { content.push({format,input,expected}); }
const object={z:' É雪😀 ',a:1,nested:{b:2,a:3}};
const json=JSON.stringify(object);
row('warehouse_hash',json,wh.hashOf(object));
for(const dims of [{}, {z:'',a:null,b:false,c:0,nested:{z:2,a:1},'é':'雪'}]) row('dimensions_key',wh.stable(dims),wh.dimsKey(dims));
row('provider_cache_key',JSON.stringify(cache.stable(object)),cache.cacheKey('test.operation',object));
row('short_hash',json,campaign.hashOf(object));
if(campaign.hashOf(object)!==creative.hash(object)) throw Error('creative hash mismatch');
row('share_hash',JSON.stringify([2,object]),share.hashOf(object));
const job={status:'running',steps:[{a:1}],message:'é雪😀'};
row('job_revision',JSON.stringify([job.status,job.steps,job.message]),revision.revOf(job));
for(const text of ['', 'é雪😀', 'a.b|c', ' \uFEFFUSER@EXAMPLE.COM\uFEFF ']) {
 if(await workerEdge.sha(text)!==edge.tokenKey(text)) throw Error('worker edge mismatch');
 row('edge_token_key',text,edge.tokenKey(text)); row('edge_version_file',text,edge.versionFile(text)); row('edge_held_file',text,edge.heldFile(text));
 row('page_hash',text,page.hash(text)); row('keyword_id',text,keyword.hid(text)); row('research_id',text,research.hid(text));
 if(research.hid(text)!==social.hid(text)) throw Error('research mismatch');
 row('plan_source_id',text,plan.sid(text)); row('plan_step_id',text,step.sid(text));
 row('normalized_contact_hash',text,contact.sha(text));
 if(contact.sha(text)!==journalist.sha(text)) throw Error('contact mismatch');
}
const body=object;
row('snapshot_stamp',JSON.stringify(body),${hashExpression('pipeline/abm-lp/snapshot.ts',81)});
const blocks=[],e={title:'é雪',subtitle:null,meta:{}},ed={name:'base',color:'#fff'},brand={},PDF_LOOK=1;
row('ebook_stamp',JSON.stringify({blocks,t:e.title,s:e.subtitle,m:e.meta,n:ed.name,c:ed.color,b:brand,pdf:PDF_LOOK}),${hashExpression('pipeline/abm-lp/proof.ts',223)});
const editions={a:{stamp:'first'},b:{stamp:'second'}};
row('ebook_stamp',Object.values(editions).map(x=>x.stamp).join('.'),${hashExpression('pipeline/abm-lp/proof.ts',236)});
const got={bytes:Buffer.from([0,255,128,13,10])},pic=got;
const sql='-- vector only\\nselect 1;';
row('migration_checksum',sql,${hashExpression('pipeline/migrate.ts',33)});
row('file_hash',got.bytes.toString('hex'),${hashExpression('pipeline/competitors/landing.ts',42)});
if(${hashExpression('pipeline/competitors/market.ts',82)}!==content.at(-1).expected)throw Error('image hash mismatch');
for(const event of [{},{event_type:'sent',timestamp:1700000000,campaign_id:'é雪',email:'A@B',step:0}]) {
 const input=[event.event_type,event.timestamp,event.campaign_id,event.lead_email??event.email,event.email_id,event.step].map(x=>String(x??'')).join('|');
 row('sender_event_key',input,sender.eventKey(event));
}
const keys={abm:abm.key().toString('hex'),gen:gen.secret().toString('hex'),meta:meta.secret().toString('hex'),x:x.tokenKey().toString('hex')};
const result={seals,assets,content,keys,secret:tag.secret(),entropy:entropy.toString('hex'),hashes,apiKey,inserted,
  tokens:{invite:access.newToken(),code:oauth.token('gtmk_'),access:oauth.token('gtmo_'),refresh:oauth.token('gtmr_')},
  shared:shared.whoOf('ws','dental|us','maps'),ip:tag.ipHash('127.0.0.1','ws','2026-12-18'),
  account,accountVerified:tag.signedTokenId('ws',account),reader:proof.readerPath('pub','base'),
  edit,editVerified:site.readEditToken(edit,now),editExpired:site.readEditToken(edit,now+7200000),
  seal:{payload,sealed}};
const supplied=process.argv[2] ? JSON.parse(process.argv[2]) : null;
if(supplied) {
  if(supplied.seals?.length!==seals.length)throw Error('Missing Rust seals');
  for (const [i,value] of (supplied.seals || []).entries()) {
    const row=seals[i], impl={abm,x,gen,meta}[row.name];
    const opened=(impl.unseal || impl.open)(value);
    const text=['abm','x'].includes(row.name)?JSON.stringify(opened):opened;
    if(text!==row.plaintext || value!==row.sealed)throw Error('Rust seal rejected '+row.name);
  }
  if(JSON.stringify(supplied.assets)!==JSON.stringify(assets.map(x=>x.url)))throw Error('Rust assets mismatch');
  if(JSON.stringify(supplied.content)!==JSON.stringify(content.map(x=>x.expected)))throw Error('Rust content mismatch');
  if(supplied.edit!==edit || !site.readEditToken(supplied.edit,now))throw Error('Rust edit rejected');
  if(supplied.account!==account || !tag.signedTokenId('ws',supplied.account))throw Error('Rust account rejected');
  if(supplied.reader!==result.reader)throw Error('Rust ebook mismatch');
  if(supplied.shared!==result.shared)throw Error('Rust shared mismatch');
}
console.log(JSON.stringify(result,null,2));
`;
const worker = resolve(dir,'.golden-worker.mts');
try {
  writeFileSync(worker,program);
  const options={cwd:root,env:{PATH:process.env.PATH,HOME:home},encoding:'utf8'};
  let run=spawnSync(process.execPath,[resolve(root,'.oss-ref/node_modules/.bin/tsx'),worker,...process.argv.slice(2)],options);
  // The CLI's IPC socket is forbidden in some sandboxes. Fall back only for
  // that precise failure, using the same installation's official Node loader.
  if(run.status!==0 && /listen EPERM/.test(run.stderr)) {
    run=spawnSync(process.execPath,['--import',resolve(root,'.oss-ref/node_modules/tsx/dist/loader.mjs'),worker,...process.argv.slice(2)],options);
  }
  if(run.status!==0)throw Error(run.stderr || `tsx failed ${run.status}`);
  if(process.argv.length===2)writeFileSync(resolve(dir,'golden.json'),run.stdout);
  else process.stdout.write(run.stdout);
} finally { unlinkSync(worker); }
