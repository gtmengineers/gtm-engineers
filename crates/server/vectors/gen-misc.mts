// Run with an empty environment and HOME. The reference is read-only; fetch is an in-memory fake.
import { writeFileSync } from 'node:fs';
const { fetchPage } = await import(new URL('../../../.oss-ref/pipeline/imports/x-bookmarks.ts', import.meta.url).href);
const pages = [
 {data:[{id:'1',text:'first',author_id:'a',created_at:'2026-12-01T00:00:00Z'}],includes:{users:[{id:'a',username:'author',name:'Author'}]},meta:{next_token:'next'}},
 {data:[{id:'1',text:'updated',author_id:'missing'},{id:'2',text:'second',author_id:'missing'}]},
 {},
];
const vectors=[];
for(const page of pages) {
 globalThis.fetch = async () => new Response(JSON.stringify(page), {status:200});
 vectors.push({page,expected:await fetchPage({access:'fake',expires:0,userId:'123'})});
}
writeFileSync(process.argv[2]!,JSON.stringify(vectors,null,2)+'\n');
