import { createServer } from "node:http";
import { appendFileSync } from "node:fs";
const LOG = process.argv[2];
createServer((req, res) => {
  const parts = []; req.on("data", (d) => parts.push(d)); req.on("end", () => { const b = Buffer.concat(parts).toString("utf8");
    appendFileSync(LOG, JSON.stringify({ m: req.method, url: req.url, key: req.headers["x-lp-edge-key"], ct: req.headers["content-type"], body: b }) + "\n");
    if (req.url.startsWith("/a/")) { res.writeHead(302, { location: "https://files.example/ebook.pdf", "x-from": "app" }).end("ebook"); return; }
    res.writeHead(req.url.includes("slug=fail") ? 500 : 200, { "content-type": "application/json" }).end("{}");
  });
}).listen(3872, "127.0.0.1");
