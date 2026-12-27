"use client";
// Video editor: the wait screen while the video is read, planned and checked.
import { useState, useEffect } from "react";
import { niceName, Stepper } from "./shared";
import { Icon } from "@/components/icons";

/** Before there's a storyboard: the same dark editor, one calm working state (or what went wrong). */
export function EditorWait({ id, name, stage, step, error, plan }: { id?: string; name: string; stage?: string; step?: string; error?: string; plan?: string }) {
  const [retrying, setRetrying] = useState(false);
  const steps: [string, string, string[]][] = [
    ["Getting your clip ready", "a minute", ["uploading", "preparing"]],
    ["Reading your words and where you are", "a minute", ["script", "briefing", "briefed"]],
    ["Your Claude plans every moment", "about a minute", ["planning"]],
    ["Drawing every moment", "a few seconds", ["building"]],
    ["Your Claude animates the big moments and checks every frame", "about 2 minutes", ["checking"]],
  ];
  const at = Math.max(0, steps.findIndex(([, , st]) => st.includes(stage ?? "")));
  const [clipOk, setClipOk] = useState(true);
  useEffect(() => { setClipOk(true); }, [stage]);
  const title = niceName(name);
  return (
    <div className="vx ve wt">
      <header className="vx-top"><div className="vx-name"><a className="vx-back" href="/creatives/video" aria-label="Your videos">←</a><div><b>{title}</b><span>{error ? "Stopped" : "Making your storyboard"}</span></div></div><Stepper at={3} /><span className="wt-sp" /></header>
      <div className="wt-main">
        <div className="wt-clip">{id && clipOk ? <video key={stage} src={`/api/video/${id}/file?f=clean`} autoPlay muted loop playsInline onError={() => setClipOk(false)} /> : <span className="wt-ph"><Icon name="video" size={22} /><small>Your clip shows here once it&rsquo;s ready</small></span>}</div>
        <div className="wt-steps">
          {error ? <>
            <h1>That stopped part way</h1>
            <p className="wt-err">{error}</p>
            {id && <div className="vx-row"><button className="vx-export" disabled={retrying} onClick={async () => { setRetrying(true); await fetch(`/api/video/${id}/v2`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "plan" }) }).catch(() => {}); location.reload(); }}>{retrying ? "Starting again…" : "Try again"}</button><a className="vx-ghost" href="/creatives/video">Back to your videos</a></div>}
          </> : <>
            <h1>Your storyboard is on its way</h1>
            {plan && <div className="sb-plan wt-plan"><span className="dr-lab">Claude&rsquo;s plan</span><p>{plan}</p></div>}
            <ol>{steps.map(([t, how], i) => (
              <li key={t} className={i < at ? "done" : i === at ? "now" : ""}><i>{i < at ? "✓" : i === at ? "" : i + 1}</i><span><b>{t}</b><small>{i < at ? "Done" : i === at ? (step && (i === 2 || (i === 4 && /^Your Claude/.test(step))) ? step.replace(/^Your Claude is /, "Claude is ") : `Now · ${how}`) : how}</small></span></li>))}</ol>
            <p className="wt-leave">You can leave this page. It will be waiting in Your videos.</p>
          </>}
        </div>
      </div>
    </div>
  );
}
