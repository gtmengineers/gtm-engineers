"use client";
// "Save to swipe file" for things already on screen (Viral posts, competitor ads). Saves into a sensible folder
// by name (made if missing) and says where it went; once saved it reads "In swipe file" and links there.
import Link from "next/link";
import { Icon } from "./icons";
import { act } from "@/lib/store";
import { swipe, useSwipe, type SwipeType } from "@/lib/swipe";

export function SaveToSwipe({ url, title, text, type, folder, tags }: { url: string; title: string; text?: string; type: SwipeType; folder: string; tags?: string[] }) {
  const s = useSwipe();
  const saved = s.items.find((i) => i.url === url);
  if (saved) return <Link className="btn small ghost" href={`/swipe?folder=${saved.folder}`} title="Open it in Swipe files"><Icon name="bookmark" size={12} />In swipe file</Link>;
  return <button className="btn small ghost" title={`Save to Swipe files › ${folder}`} onClick={() => { try { const r = swipe.save({ url, title, text, type, folder, tags, source: "app" }); act.notify(`Saved to ${r.folder.name}`, `/swipe?folder=${r.folder.id}`); } catch { act.notify("Could not save that one"); } }}><Icon name="bookmark" size={12} />Save to swipe file</button>;
}
