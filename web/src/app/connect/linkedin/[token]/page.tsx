// A connect link: a teammate opens it without an app login, sees who invited them, and connects their own
// LinkedIn. Live: GET /api/connect/linkedin/:token (Rust; Node's page checked the token on the server). Demo: "demo-<person>"
// links run in the browser on the demo workspace.
import { useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";
import { Mark } from "@/components/tool-logo";
import { isLive } from "@/lib/mode";
import { ConnectButton, DemoInvite } from "./connect";

type InviteView =
  | { state: "missing" }
  | { state: "expired"; by: string; company: string }
  | { state: "revoked"; by: string; company: string }
  | { state: "open"; by: string; company: string; name: string; connectedAs?: string; photo?: string | null }
  | { state: "done"; by: string; company: string; name: string; connectedAs?: string; photo?: string | null };

export default function ConnectLinkedIn({ params }: { params: { token: string } }) {
  const { token } = params;
  const failed = useSearchParams().get("failed");
  const [v, setV] = useState<InviteView | null>(null);
  useEffect(() => {
    if (!isLive()) return;
    fetch(`/api/connect/linkedin/${encodeURIComponent(token)}`)
      .then((r) => r.json() as Promise<InviteView>)
      .then(setV)
      .catch((): void => setV({ state: "missing" }));
  }, [token]);
  if (!isLive()) return <Shell><DemoInvite token={token} /></Shell>;
  if (!v) return <main className="obd authpage" aria-busy="true"><div className="obdtop"><Mark size={24} /></div></main>;
  return (
    <Shell>
      {v.state === "missing" ? <><h1>This link doesn&apos;t work</h1><p className="dim">Ask whoever sent it for a new one.</p></>
        : v.state === "revoked" ? <><h1>This link was stopped</h1><p className="dim">Ask {v.by} for a new one.</p></>
        : v.state === "expired" ? <><h1>This link expired</h1><p className="dim">Links last 7 days. Ask {v.by} for a new one.</p></>
        : v.state === "done" ? <><h1>You&apos;re connected</h1><p className="dim">{v.connectedAs ? <>LinkedIn connected as <b>{v.connectedAs}</b> for {v.company}. </> : null}You can close this page.</p></>
        : <>
          <h1>Connect your LinkedIn</h1>
          <p className="dim">{v.by} invited you{v.name ? ` (${v.name})` : ""} to post on LinkedIn with {v.company}. Nothing posts without your team&apos;s approval.</p>
          {failed ? <p className="small errtext" role="alert">LinkedIn sign-in didn&apos;t finish · try again</p> : null}
          <ConnectButton token={token} />
          <p className="tiny dim">You sign in on LinkedIn&apos;s own page. We never see your password. Disconnect any time.</p>
        </>}
    </Shell>
  );
}

function Shell({ children }: { children: React.ReactNode }) {
  return <main className="obd authpage"><div className="obdtop"><Mark size={24} /></div>{children}</main>;
}
