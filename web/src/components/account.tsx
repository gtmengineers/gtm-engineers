"use client";
// Settings › Account: Profile, Appearance › Theme, Session. No Password section: sign-in is an email link or Google
// (only the store reviewer has a password).
import { SRow, SSection } from "@/components/settings-ui";
import { useEffect, useState } from "react";
import { isLive } from "@/lib/mode";
import { forget } from "@/lib/analytics";
import { useStore } from "@/lib/store";
import { useGtm } from "@/lib/gtm";

type Me = { email: string; name: string; current: string; workspaces: { id: string; name: string; role: string }[] };
type Theme = "light" | "dark" | "system";

export function applyTheme(t: Theme) {
  try { if (t === "light") localStorage.removeItem("gtm-theme"); else localStorage.setItem("gtm-theme", t); } catch {}
  if (t === "light") document.documentElement.removeAttribute("data-theme"); else document.documentElement.setAttribute("data-theme", t);
}

export function AccountTab() {
  const [me, setMe] = useState<Me | null>(null); const [err, setErr] = useState<string | null>(null);
  const [theme, setTheme] = useState<Theme>("light");
  // The demo signs in as our staff account; show the demo company's own person instead.
  const st = useStore(); const g = useGtm();
  const demoMe = (j: Me): Me => { if (isLive() || !/owner|gtmengineers/i.test(`${j.name} ${j.email}`)) return j; const n = g.social.accounts.profile.name && g.social.accounts.profile.name !== "You" ? g.social.accounts.profile.name : "Ana Ruiz"; return { ...j, name: n, email: `${n.split(" ")[0]!.toLowerCase()}@${(st.context?.site ?? "fernway.io").replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "")}` }; };
  useEffect(() => { fetch("/api/account", { cache: "no-store" }).then((r) => r.json()).then((j) => (j.error ? setErr(j.error) : setMe(demoMe(j)))).catch(() => setErr("Couldn't load")); }, []);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { try { const t = localStorage.getItem("gtm-theme"); setTheme(t === "dark" || t === "system" ? t : "light"); } catch {} }, []);
  return (
    <div className="stsecs">
      {/* The sections' own 36px gap, nothing added. */}
      <SSection title="You">
        <SRow label="Name">{!me ? <span className="sp-skel" style={{ width: 140 }} /> : <span>{me.name || "Not set"}</span>}</SRow>
        <SRow label="Email" hint="You sign in with it">{!me ? <span className="sp-skel" style={{ width: 200 }} /> : <span className="dim">{me.email}</span>}</SRow>
        {err && <SRow label=""><span className="small" style={{ color: "var(--er)" }}>{err}</span></SRow>}
      </SSection>
      <SSection title="Appearance">
        <SRow label="Theme" hint="Kept in this browser"><div className="chips" role="radiogroup" aria-label="Theme">{([["light", "☀ Light"], ["dark", "☾ Dark"], ["system", "▭ System"]] as const).map(([k, l]) => <button key={k} role="radio" aria-checked={theme === k} className={theme === k ? "on" : ""} title={k === "system" ? "Follow your computer's setting" : undefined} onClick={() => { setTheme(k); applyTheme(k); }}>{l}</button>)}</div></SRow>
      </SSection>
      <SSection title="Session">
        <SRow label="Sign out" hint="On this device">{isLive() ? <form action="/signout" method="post" onSubmit={() => forget()}><button className="btn" type="submit">Log out</button></form> : <button className="btn" disabled title="Demo">Log out</button>}</SRow>
      </SSection>
    </div>
  );
}
