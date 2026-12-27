import ts from 'typescript';
import {readdirSync,readFileSync,existsSync} from 'node:fs';
import {resolve,relative,dirname} from 'node:path';
const root=resolve(import.meta.dirname,'../src');
const shims=new Map([['next/link','link.tsx'],['next/navigation','navigation.tsx'],['next/font/google','font.ts'],['next/dynamic','dynamic.tsx']]);
const config=JSON.parse(readFileSync(resolve(root,'../tsconfig.json'),'utf8'));
const vite=readFileSync(resolve(root,'../vite.config.ts'),'utf8');
const errors=[];
function walk(dir){return readdirSync(dir,{withFileTypes:true}).flatMap(e=>e.isDirectory()?walk(resolve(dir,e.name)):[resolve(dir,e.name)]);}
function check(spec,file){
 const target=spec.startsWith('@/') ? resolve(root,spec.slice(2)) : spec.startsWith('.') ? resolve(root,dirname(file),spec) : null;
 if(target && /^(?:lib\/(?:server(?:\/|$)|auth(?:\.|$)|supabase\/(?:server|refresh)(?:\.|$)))|^pipeline\/(?:db|server)(?:\.|$)/.test(relative(root,target)))errors.push(`${file}: forbidden server module ${spec}`);

 if(shims.has(spec)){
  const path=`src/shims/${shims.get(spec)}`;
  if(!existsSync(resolve(root,'..',path)) || config.compilerOptions.paths[spec]?.[0]!==path || !vite.includes(`'${spec}':local('./${path}')`))errors.push(`${file}: ${spec} has no verified local alias`);
  return;
 }
 if(/^(node:|pg(?:\/|$)|next(?:\/|$)|server-only(?:\/|$)|(?:fs|path|crypto)(?:\/|$))/.test(spec)||/(?:^|\/)lib\/server(?:\/|$)/.test(spec)||/(?:^|\/)lib\/auth(?:\.|\/|$)/.test(spec)||/supabase\/(?:server|refresh)(?:\.|$)/.test(spec))errors.push(`${file}: forbidden import ${spec}`);
}
for(const file of walk(root).filter(f=>/\.[cm]?[jt]sx?$/.test(f))){const name=relative(root,file),ast=ts.createSourceFile(file,readFileSync(file,'utf8'),ts.ScriptTarget.Latest,true);
 function visit(n){
  if((ts.isImportDeclaration(n)||ts.isExportDeclaration(n))&&n.moduleSpecifier&&ts.isStringLiteral(n.moduleSpecifier))check(n.moduleSpecifier.text,name);
  if(ts.isImportTypeNode(n)&&ts.isLiteralTypeNode(n.argument)&&ts.isStringLiteral(n.argument.literal))check(n.argument.literal.text,name);
  if(ts.isCallExpression(n)&&(n.expression.kind===ts.SyntaxKind.ImportKeyword||n.expression.getText(ast)==='require')){
   if(n.arguments[0]&&ts.isStringLiteral(n.arguments[0]))check(n.arguments[0].text,name);
   else errors.push(`${name}: nonliteral module import cannot be checked`);
  }
  ts.forEachChild(n,visit);
 }visit(ast);
 if(/(?:^|\/)lib\/(?:server\/|auth\.ts$|supabase\/(?:server|refresh)\.ts$)/.test(name))errors.push(`${name}: server-only file`);
}
if(errors.length){console.error(errors.join('\n'));process.exit(1);}
console.log('Browser source check passed (Next imports resolve only to local shims).');
