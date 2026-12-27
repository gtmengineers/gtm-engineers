"use client";
// The main button of a long form, pinned to the bottom of the view so it's always visible. Put it last inside the form.
import type { ReactNode } from "react";

export function PinnedBar({ children, note }: { children: ReactNode; note?: ReactNode }) {
  return (
    <div className="pinbar">
      <style>{`
.pinbar { position: sticky; bottom: 0; z-index: 5; display: flex; align-items: center; justify-content: flex-end; gap: 12px; margin-top: 16px; padding: 12px 0; background: var(--n0); border-top: 1px solid var(--line); }
.pinbar .pinnote { margin-right: auto; font-size: 13px; color: var(--n500); }
`}</style>
      {note ? <span className="pinnote">{note}</span> : null}
      {children}
    </div>
  );
}
