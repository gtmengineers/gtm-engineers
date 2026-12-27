// The tools an AI sees, as the owner's app lists them over MCP (pipeline/mcp.ts + pipeline/engine/tools.ts): name,
// description, input schema (with the shared parameter help), read/destructive flags and the instructions sent on
// connect. Written to contracts/tools.json and contracts/mcp-instructions.txt for crates/tools and crates/mcp.
// No database or network: the server is built and listed in memory.
// Usage, from the Node app root (.pa-ref): WALLET=off tsx <this> <contracts folder>
import { writeFileSync } from "node:fs";
import { join } from "node:path";
const R = process.cwd();
process.env.DATABASE_URL ??= "postgres://nobody@127.0.0.1:1/none";
const { Client } = await import(R + "/node_modules/@modelcontextprotocol/sdk/dist/esm/client/index.js");
const { InMemoryTransport } = await import(R + "/node_modules/@modelcontextprotocol/sdk/dist/esm/inMemory.js");
const M = await import(R + "/pipeline/mcp.ts");
const T = await import(R + "/pipeline/engine/tools.ts");

// A builder in the in-app panel sees every tool (interactive and builder ones too).
const server = M.buildMcpServer("00000000-0000-0000-0000-000000000000", "thread", { id: "op", name: "Builder", all_clients: true, workspace_ids: [] });
const [a, b] = InMemoryTransport.createLinkedPair();
await server.connect(a);
const client = new Client({ name: "gen", version: "1" });
await client.connect(b);
const listed = new Map((await client.listTools()).tools.map((t: any) => [t.name, t]));
const out = T.TOOLS.map((t: any) => {
  const l: any = listed.get(t.name);
  if (!l) throw new Error(`not listed: ${t.name}`);
  return {
    name: t.name, description: l.description, interactive: !!t.interactive, builder: !!t.operator, reads: !T.writesSomething(t.name),
    destructive: T.DESTRUCTIVE_TOOLS.has(t.name), input: l.inputSchema,
  };
});
writeFileSync(join(process.argv[2]!, "tools.json"), JSON.stringify(out, null, 1) + "\n");
// No wallet on this app: the status line drops it.
writeFileSync(join(process.argv[2]!, "mcp-instructions.txt"), M.INSTRUCTIONS.replace(", which tools are connected, money left in the wallet.", " and which tools are connected."));
console.log(`${out.length} tools`);
process.exit(0);
