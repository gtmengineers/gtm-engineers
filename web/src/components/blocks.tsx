"use client";
// How a draft block renders in the editor and on a shared link: tables, FAQ, images, video, highlighted terms, placed links.
import type { Block } from "@/lib/types";

export function Marked({ t, hl, links }: { t: string; hl?: string | null; links?: { url: string; anchor: string }[] }) {
  const words = [...(hl ? [hl] : []), ...(links ?? []).map((l) => l.anchor)].filter(Boolean);
  if (!words.length) return <>{t}</>;
  const re = new RegExp(`(${words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "gi");
  return <>{t.split(re).map((part, i) => hl && part.toLowerCase() === hl.toLowerCase() ? <mark key={i}>{part}</mark> : links?.some((l) => l.anchor.toLowerCase() === part.toLowerCase()) ? <u key={i} style={{ color: "var(--accent)" }}>{part}</u> : part)}</>;
}

export function BlockBody({ b, hl, links }: { b: Block; hl?: string | null; links?: { url: string; anchor: string }[] }) {
  if (b.kind === "table") {
    const rows = b.text.split("\n").filter((r) => !/^\|\s*-/.test(r)).map((r) => r.split("|").slice(1, -1).map((c) => c.trim()));
    return <table><tbody>{rows.map((r, i) => <tr key={i}>{r.map((c, j) => i === 0 ? <th key={j}>{c}</th> : <td key={j}><Marked t={c} hl={hl} /></td>)}</tr>)}</tbody></table>;
  }
  if (b.kind === "video") return <div className="video">▶ {b.text}</div>;
  // eslint-disable-next-line @next/next/no-img-element
  if (b.kind === "image") return b.img ? <figure className="imgslot has"><img src={`/api/infographics/file?k=${encodeURIComponent(b.img.key)}`} alt={b.img.alt} />{b.img.caption && <figcaption className="tiny dim">{b.img.caption}</figcaption>}</figure> : <div className="imgph">🖼 Image · alt text: {b.text}</div>;
  if (b.kind === "faq") return <div>{b.text.split("\n").map((l, i) => <div key={i} style={{ fontWeight: l.startsWith("Q:") ? 700 : 400 }}><Marked t={l} hl={hl} /></div>)}</div>;
  if (b.text.startsWith("Related: ")) return <>Related: {b.text.slice(9).split(" · ").map((a, i) => <span key={a}>{i ? " · " : ""}<u style={{ color: "var(--accent)" }}>{a}</u></span>)}</>;
  return <Marked t={b.text} hl={hl} links={links} />;
}
