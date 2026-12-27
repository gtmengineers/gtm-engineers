// One form layout for setup screens: a card with a title, and rows with the label in a fixed left
// column and the control, then its hint or error, on the right. Styles: .fx* in app/globals.css.
import type { ReactNode } from "react";

export const FxCard = ({ title, sub, action, children }: { title: string; sub?: ReactNode; action?: ReactNode; children: ReactNode }) =>
  <section className="fxcard"><div className="fxcard-h" style={action ? { flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 12 } : undefined}><span className="col" style={{ gap: 2 }}><b>{title}</b>{sub && <span className="small dim">{sub}</span>}</span>{action}</div>{children}</section>;

export const FxRow = ({ label, hint, error, children }: { label: string; hint?: ReactNode; error?: string; children: ReactNode }) =>
  <div className={`fxrow${error ? " bad" : ""}`}><span className="fxl">{label}</span><div className="fxc">{children}{error ? <span className="fxerr" role="alert">{error}</span> : hint ? <span className="fxmeta"><span>{hint}</span></span> : null}</div></div>;

/** A checkbox with its label and a quiet note, aligned (the note wraps under the label, not under the box). */
export const FxCheck = ({ checked, onChange, label, note, warn }: { checked: boolean; onChange: (v: boolean) => void; label: string; note?: string; warn?: boolean }) =>
  <label style={{ display: "flex", gap: 10, alignItems: "flex-start", cursor: "pointer" }}>
    <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} style={{ marginTop: 3, flex: "none" }} />
    <span className="col" style={{ gap: 2, minWidth: 0 }}><span className="small" style={{ fontWeight: 500 }}>{label}</span>{note && <span className="tiny" style={{ color: warn ? "var(--wn)" : "var(--dim)" }}>{note}</span>}</span>
  </label>;
