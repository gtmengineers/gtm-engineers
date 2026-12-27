// The approve screen an AI app sends the person to. They pick the company and how much the app may do, then
// Approve sends a one-time code back to the app. Data: GET /api/oauth/authorize/context (Rust), which checks the
// app, its return address and PKCE as Node's server page did.
import { useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";
import { Wordmark } from "@/components/tool-logo";

type Ctx =
  | { fail: string }
  | { redirect: string }
  | {
      client: { id: string; name: string };
      email: string;
      company: string;
      companies: { id: string; name: string; role: string }[];
      asked: ("read" | "draft")[];
      labels: { read: string; draft: string };
      hidden: Record<string, string>;
    };

function Fail({ msg }: { msg: string }) {
  return <main className="obd authpage"><div className="obdtop"><Wordmark size={24} /></div><h1>This link can&apos;t be used</h1><p className="dim">{msg}</p></main>;
}

export default function Authorize() {
  const sp = useSearchParams();
  const [ctx, setCtx] = useState<Ctx | null>(null);
  useEffect(() => {
    fetch(`/api/oauth/authorize/context?${sp.toString()}`, { credentials: "same-origin" })
      .then((r) => r.json() as Promise<Ctx>)
      .then((c) => { if ("redirect" in c) window.location.replace(c.redirect); else setCtx(c); })
      .catch(() => setCtx({ fail: "This page couldn't load. Try again." }));
  }, [sp]);
  if (!ctx || "redirect" in ctx) return <main className="obd authpage" aria-busy="true"><div className="obdtop"><Wordmark size={24} /></div></main>;
  if ("fail" in ctx) return <Fail msg={ctx.fail} />;
  const { client, email, company, companies, asked, labels, hidden } = ctx;
  // Where the code goes, so an app that calls itself "Claude" but sends to someone else's site shows (security review,
  // 2 Dec 2026).
  const dest = (() => { try { const u = new URL(hidden.redirect_uri ?? ""); return ["127.0.0.1", "localhost", "[::1]"].includes(u.hostname) ? "this computer" : u.protocol === "https:" || u.protocol === "http:" ? u.hostname : `${u.protocol}//`; } catch { return "an unknown address"; } })();
  return (
    <main className="obd authpage">
      <div className="obdtop"><Wordmark size={24} /></div>
      <h1>Let {client.name} work in GTM Engineers?</h1>
      <p className="dim" title="The name is what the app calls itself. Approve only if you started this from your AI app and you know the address.">
        An app that says it is <b>{client.name}</b>, sending you back to <b>{dest}</b>
      </p>
      <p className="dim">Signed in as <b>{email}</b>. You can disconnect it any time in Settings → Your AI.</p>
      <form className="authform" method="post" action="/api/oauth/authorize">
        {Object.entries(hidden).map(([k, v]) => <input key={k} type="hidden" name={k} value={v} />)}
        <label className="small" htmlFor="company">Company</label>
        <select id="company" name="company" className="input" defaultValue={company}>
          {companies.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
        <fieldset style={{ border: 0, padding: 0, margin: "8px 0", display: "flex", flexDirection: "column", gap: 6 }}>
          <legend className="small">It may</legend>
          <label className="small"><input type="checkbox" checked disabled readOnly /> {labels.read}</label>
          <label className="small"><input type="checkbox" name="draft" id="draft" defaultChecked={asked.includes("draft")} /> {labels.draft}</label>
          <span className="small dim">Nothing goes live or gets sent without you approving it in the app.</span>
        </fieldset>
        <div className="row" style={{ gap: 8 }}>
          <button className="btn primary" type="submit" name="decision" value="approve">Approve {client.name}</button>
          <button className="btn ghost" type="submit" name="decision" value="deny">Cancel</button>
        </div>
      </form>
    </main>
  );
}
