// The AI tools as the owner's app defines them (pipeline/engine/tools.ts): name, description, builder-only, reads, and
// the input schema. Run from .pa-ref: `cd .pa-ref && PROVIDER_MODE=mock npx tsx ../crates/tools/vectors/gen-tools.mts >
// ../contracts/tools.json`. Nothing is called; only the definitions are read.
const { z } = await import(process.cwd() + "/node_modules/zod/index.js");
const { TOOLS, READ_TOOLS } = await import(process.cwd() + "/pipeline/engine/tools.ts");
const out = TOOLS.map((t: any) => ({ name: t.name, description: t.description, interactive: !!t.interactive, builder: !!t.operator, reads: READ_TOOLS.has(t.name), input: z.toJSONSchema(t.input, { io: "input" }) }));
console.log(JSON.stringify(out, null, 1));
