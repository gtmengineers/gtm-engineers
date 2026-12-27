"use client";
// Small toasts ("✓ Imported 5 records", the linked-table note): bottom right, gone after a few
// seconds. ImportedToast reads ?linked=<company table> (and ?imported=N, when the table hasn't shown it) on the page a
// find import lands on, then takes them off the address so a reload doesn't show them again.
import { useEffect, useState } from "react";
import "@/app/find.css";

export type ToastItem = { id: string; text: string; tone?: "ok" | "info" };

export function Toasts({ items, onGone, ms = 6000 }: { items: ToastItem[]; onGone: (id: string) => void; ms?: number }) {
  useEffect(() => {
    const ts = items.map((t) => setTimeout(() => onGone(t.id), ms));
    return () => ts.forEach(clearTimeout);
  }, [items, onGone, ms]);
  if (!items.length) return null;
  return (
    <div className="ftoasts" role="status" aria-live="polite">
      {items.map((t) => (
        <div key={t.id} className={`ftoast ${t.tone ?? "ok"}`}>
          <span className="ftoast-ic" aria-hidden>{t.tone === "info" ? "i" : "✓"}</span>
          <span>{t.text}</span>
          <button type="button" aria-label="Close" onClick={() => onGone(t.id)}>×</button>
        </div>
      ))}
    </div>
  );
}

export function ImportedToast() {
  const [items, setItems] = useState<ToastItem[]>([]);
  useEffect(() => {
    // The table shows "Imported N records" itself when it can (it takes ?imported off first); this shows it otherwise.
    const u = new URL(location.href);
    const n = Number(u.searchParams.get("imported") ?? NaN);
    const linked = u.searchParams.get("linked");
    if (!Number.isFinite(n) && !linked) return;
    const next: ToastItem[] = [];
    if (linked) next.push({ id: "linked", tone: "info", text: `“${linked}” now has a People search column; people at companies added there come here while its Auto-run is on.` });
    if (Number.isFinite(n)) next.push({ id: "imported", tone: "ok", text: `Imported ${n.toLocaleString("en-US")} ${n === 1 ? "record" : "records"}` });
    setItems(next);
    u.searchParams.delete("imported"); u.searchParams.delete("linked");
    const t = setTimeout(() => history.replaceState(history.state, "", u.pathname + u.search + u.hash), 400);
    return () => clearTimeout(t);
  }, []);
  return <Toasts items={items} onGone={(id) => setItems((xs) => xs.filter((x) => x.id !== id))} />;
}
