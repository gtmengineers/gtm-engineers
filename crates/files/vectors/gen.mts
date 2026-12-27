// Signed requests from aws4fetch (what Node's files.ts uses), with a fixed clock, for crates/files/tests/sigv4.rs.
import { writeFileSync } from "node:fs";
const { AwsClient } = await import(process.cwd() + "/node_modules/aws4fetch/dist/aws4fetch.esm.mjs");
const c = new AwsClient({ accessKeyId: "AKIDEXAMPLE", secretAccessKey: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", service: "s3", region: "auto" });
const url = "https://acct123.r2.cloudflarestorage.com/bucket/ads/co_1/pic%20one.png";
const datetime = "20261218T090000Z";
const g = new URL(url); g.searchParams.set("X-Amz-Expires", "7200");
const pre = await c.sign(g.toString(), { method: "GET", aws: { signQuery: true, datetime } });
const body = new TextEncoder().encode("hello");
const put = await c.sign(url, { method: "PUT", body, headers: { "content-type": "image/png", "cache-control": "private, max-age=31536000, immutable" }, aws: { datetime } });
writeFileSync(process.argv[2], JSON.stringify({ presign: pre.url, put_auth: put.headers.get("authorization"), put_sha: put.headers.get("x-amz-content-sha256") }, null, 1));
