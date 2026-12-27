// Loaded into the app's chat-first worker for this check only (`--import`): fetches of the test host
// watch.trg-test.example go to the check's local test page. The app's safe fetch is left as it is: its address check
// sees a public address for that one name, and its pinned socket is pointed at the local page instead. Every other
// address is untouched.
import dns from "node:dns";
import http from "node:http";
import { syncBuiltinESMExports } from "node:module";

const HOST = "watch.trg-test.example";
const port = Number(process.env.PAGE_HOOK_PORT);
if (port) {
  const lookup = dns.promises.lookup;
  dns.promises.lookup = (host, o) => (host === HOST ? Promise.resolve(o?.all ? [{ address: "93.184.216.34", family: 4 }] : { address: "93.184.216.34", family: 4 }) : lookup(host, o));
  const request = http.request;
  http.request = (opts, ...rest) => {
    if (opts && typeof opts === "object" && !(opts instanceof URL) && opts.host === HOST) {
      opts = { ...opts, port, lookup: (_n, o, cb) => (o?.all ? cb(null, [{ address: "127.0.0.1", family: 4 }]) : cb(null, "127.0.0.1", 4)) };
    }
    return request(opts, ...rest);
  };
  syncBuiltinESMExports();
}
