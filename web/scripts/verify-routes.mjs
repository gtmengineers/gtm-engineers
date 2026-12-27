// Check the generated route structure without loading application code or starting a server.
import assert from 'node:assert/strict';
import {readFileSync,readdirSync,existsSync} from 'node:fs';
import {resolve,relative,dirname} from 'node:path';
import vm from 'node:vm';
import ts from 'typescript';
import {matchRoutes} from 'react-router';
const root=resolve(import.meta.dirname,'..'),app=resolve(root,'../.pa-ref/app');
const generated=readFileSync(resolve(root,'src/routes.gen.tsx'),'utf8');
const ast=ts.createSourceFile('routes.gen.tsx',generated,ts.ScriptTarget.Latest,true,ts.ScriptKind.TSX);
const body=ast.statements.filter(n=>!ts.isImportDeclaration(n)).map(n=>n.getText(ast)).join('\n').replace('export const routes','const routes')+'\nglobalThis.result=routes;';
const js=ts.transpileModule(body,{compilerOptions:{jsx:ts.JsxEmit.React,module:ts.ModuleKind.ESNext,target:ts.ScriptTarget.ES2022}}).outputText;
const context={lazy:factory=>({factory}),React:{createElement:(type,props)=>({type,props})},PageRoute:'page',LayoutRoute:'layout'};
vm.runInNewContext(js,context);
function walk(dir){return readdirSync(dir,{withFileTypes:true}).flatMap(e=>e.name==='api'?[]:e.isDirectory()?walk(resolve(dir,e.name)):e.name==='page.tsx'?[resolve(dir,e.name)]:[]);}
const pages=walk(app);
for(const page of pages){
 const rel=relative(app,page).replaceAll('\\','/');
 const segments=relative(app,dirname(page)).split('/').filter(Boolean);
 const url='/'+segments.filter(s=>!s.startsWith('(')).map(s=>s.startsWith('[')?'route-test':s).join('/');
 const matched=matchRoutes(context.result,url);
 assert.ok(matched,`No route for ${url}`);
 const leaf=matched.at(-1).route.element;
 assert.equal(leaf.type,'page');
 assert.ok(leaf.props.component.factory.toString().includes(`./app/${rel.slice(0,-4)}`),`Wrong page for ${url}`);
 const expected=[];let dir=app;
 for(const segment of ['',...segments]){if(segment)dir=resolve(dir,segment);if(existsSync(resolve(dir,'layout.tsx')))expected.push('./app/'+relative(app,resolve(dir,'layout')).replaceAll('\\','/'));}
 const actual=matched.filter(m=>m.route.element?.type==='layout');
 assert.equal(actual.length,expected.length,`Wrong layout count for ${url}`);
 actual.forEach((m,i)=>assert.ok(m.route.element.props.component.factory.toString().includes(expected[i]),`Wrong layout for ${url}`));
}
assert.equal(context.result.at(-1).path,'*');
console.log(`Verified ${pages.length} source pages match their generated URLs and layout ancestry.`);
