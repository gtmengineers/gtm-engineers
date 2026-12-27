"use client";
import { useEffect, useState } from "react";
import { Icon } from "@/components/icons";

/** Toasts: "Queueing 58 rows…", "✓ Queued 58 rows", "✓ Running 5 rows", "✓ Imported 25 records". */
export function toast(text: string, tone: "ok" | "info" = "ok") { if (typeof window !== "undefined") window.dispatchEvent(new CustomEvent("tb-toast", { detail: { text, tone } })); }
export function Toasts() {
  const [list, setList] = useState<{ id: number; text: string; tone: string }[]>([]);
  useEffect(() => {
    const h = (e: Event) => { const d = (e as CustomEvent).detail; const id = Date.now() + Math.random(); setList((x) => [...x.filter((y) => y.text !== d.text).slice(-2), { id, ...d }]); setTimeout(() => setList((x) => x.filter((y) => y.id !== id)), 3200); };
    addEventListener("tb-toast", h); return () => removeEventListener("tb-toast", h);
  }, []);
  return <div className="tb-toasts" aria-live="polite">{list.map((t) => <div key={t.id} className={`tb-toast ${t.tone}`}>{t.tone === "ok" ? <Icon name="check2" size={13} /> : <span className="pl-spin" />}{t.text}</div>)}</div>;
}
