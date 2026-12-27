"use client";
// A shared draft: anyone with the link reads it and leaves comments, without an account. No editing, no approving.
// Same content and actions as before (the draft's current version; a comment becomes a note on the page), in the new
// app's look: the grey page, the draft on a white card, the comment box beside it (BoardUI Input, Textarea, Button).
import { useParams } from "next/navigation";
import { useState } from "react";
import { BlockBody } from "@/components/blocks";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Input } from "@/components/agent-ui/base/input/input";
import { Textarea } from "@/components/agent-ui/base/textarea/textarea";
import { AuthShell, BrandMark } from "@/components/agent-ui/kit/auth";
import { act, helpers, useLoaded, useStore } from "@/lib/store";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";

export default function SharedDraft() {
  const s = useStore(); const loaded = useLoaded();
  const { id } = useParams<{ id: string }>();
  const [name, setName] = useState(""); const [text, setText] = useState(""); const [sent, setSent] = useState(0);
  if (!loaded) return null;
  const p = s.pages.find((x) => x.shareId === id);
  if (!p || !p.versions.length) return (
    <AuthShell title="Link not found" line="Ask whoever shared it for a new one.">
      <Button className="w-full" onClick={() => { window.location.href = "/"; }}>Go to GTM Engineers</Button>
    </AuthShell>
  );
  const v = helpers.current(p);
  return (
    <main className="min-h-dvh w-full bg-background-secondary-default px-4 py-8 lg:px-8">
      <div className="mx-auto flex w-full max-w-[1040px] flex-col gap-6">
        <header className="flex flex-wrap items-center gap-3">
          <BrandMark />
          <span className="text-body-regular text-text-tertiary" title="You can read and comment. You can't edit or approve.">{s.context?.company} · Draft for review · version {v.v}</span>
        </header>
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,1fr)_320px]">
          <article className="flex min-w-0 flex-col gap-4 rounded-3xl border border-border-button-default bg-background-primary-default p-6 text-body-regular text-text-primary shadow-xs sm:p-8 [&_table]:w-full [&_td]:border-b [&_td]:border-separator-border [&_td]:py-1.5 [&_th]:text-start">
            {v.blocks.map((b) => {
              const cls = b.kind === "h1" ? "text-title-1-medium" : b.kind === "h2" ? "text-title-3-medium pt-2" : "text-body-regular";
              const Tag = b.kind === "h1" ? "h1" : b.kind === "h2" ? "h2" : "div";
              return <Tag key={b.id} className={cls} style={{ whiteSpace: "pre-wrap" }}><BlockBody b={b} /></Tag>;
            })}
          </article>
          <aside className="flex h-fit flex-col gap-4 rounded-3xl border border-border-button-default bg-background-primary-default p-6 shadow-xs">
            <h2 className="text-title-3-medium text-text-primary">Comment</h2>
            <Input name="name" label="Your name" placeholder="Your name" value={name} onChange={setName} />
            <Textarea label="What should change?" placeholder="What should change?" value={text} onChange={setText} rows={4} />
            <Button className="w-full" disabled={!name.trim() || !text.trim()} onClick={() => { act.addNote(p.id, `${name.trim()} (shared link): ${text.trim()}`); setText(""); setSent((n) => n + 1); }}>Send comment</Button>
            <LiveStatus className="text-body-2-regular text-text-secondary">{sent > 0 ? "Sent. Whoever shared it sees your comment on the draft." : ""}</LiveStatus>
          </aside>
        </div>
      </div>
    </main>
  );
}
