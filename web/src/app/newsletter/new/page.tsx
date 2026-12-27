"use client";
// Newsletter › New newsletter. One screen: name it, pick the list in their own tool, how often, what goes in, and the
// first topic. Creating it plans issue #1 and their Claude drafts it straight away; it opens in the issue editor for
// review like any other issue.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { AgentPage } from "@/components/gtm-ui";
import { CheckChips, Empty, PageHeader } from "@/components/ui";
import { PinnedBar } from "@/components/pinned-bar";
import { gtm, gtmSnapshot, useGtm, type NlList } from "@/lib/gtm";
import { CreditTag, withCredits } from "@/components/credits";
import { isLive } from "@/lib/mode";

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const SECTIONS = ["One lead piece", "2 short items", "Product news", "Customer story", "Event or webinar", "One call to action"];
const CADENCES: NlList["cadence"][] = ["twice a week", "weekly", "every 2 weeks", "monthly"];
// First-topic suggestions: a short bold title and where it came from, never cut off.
// Live: no made-up topics; empty means their Claude picks from recent pages and posts.
const TOPICS = isLive() ? [] : [
  { title: "The 3-minute renewal check", from: "Your new page · ranking #6", text: "The renewal check that takes 3 minutes" },
  { title: "5 things to check before you sign", from: "Your best LinkedIn post this month", text: "5 things to check before you sign" },
  { title: "400 contracts in one place", from: "Customer story · two weeks to set up", text: "Customer story: 400 contracts in one place in two weeks" },
];

export default function NewNewsletter() {
  const g = useGtm(); const router = useRouter(); const tool = g.newsletter.tool;
  const lists = !tool ? [] : isLive() ? [{ name: "All subscribers", count: tool.count }, { name: `New list in ${tool.name}`, count: 0 }]
    : [{ name: "All subscribers", count: tool.count }, { name: "Customers", count: 412 }, { name: "Prospects", count: 1979 }, { name: `New list in ${tool.name}`, count: 0 }];
  const [name, setName] = useState(""); const [list, setList] = useState(isLive() ? 0 : 1); const [cadence, setCadence] = useState<NlList["cadence"]>("monthly");
  const [day, setDay] = useState(2); const [time, setTime] = useState("09:00"); const [sections, setSections] = useState(["One lead piece", "Customer story", "One call to action"]);
  const [topic, setTopic] = useState("");
  const ok = name.trim().length > 1 && sections.length > 0;
  const create = () => {
    const l = lists[list]!;
    gtm.createNewsletter({ name: name.trim(), audience: l.name, count: l.count, cadence, day, time, sections: sections.join(", ") }, topic.trim());
    const issue = gtmSnapshot().newsletter.issues[0]; router.push(issue ? `/newsletter/i/${issue.id}` : "/newsletter");
  };
  return (
    <AgentPage agent="newsletter">
      <div className="pgnarrow">
        <PageHeader back={["/newsletter", "Newsletter"]} title="New newsletter" sub="Sent from your own tool, to the list you pick" />
        {!tool ? <Empty icon="mail" title="Connect your newsletter tool first" text="Issues are sent from your own Mailchimp, Kit, beehiiv or similar" action={<Link className="btn small primary" href="/newsletter">Connect a tool</Link>} /> : <>
          {/* One compact card, button pinned in view. */}
          <div className="formbox">
              <div className="sxrow"><span>Name</span><input aria-label="Newsletter name" className="input" autoFocus placeholder="Newsletter name" value={name} onChange={(e) => setName(e.target.value)} /></div>
              <div className="sxrow"><span title={`Lists in your ${tool.name} account`}>Send to</span><select aria-label="List" className="input" value={list} onChange={(e) => setList(+e.target.value)}>{lists.map((l, i) => <option key={l.name} value={i}>{l.name}{l.count ? ` · ${l.count.toLocaleString("en-US")}` : " · empty, add people in " + tool.name}</option>)}</select></div>
              <div className="sxrow"><span>How often</span><div className="chips">{CADENCES.map((c) => <button key={c} className={cadence === c ? "on" : ""} onClick={() => setCadence(c)}>{c[0]!.toUpperCase() + c.slice(1)}</button>)}</div></div>
              <div className="sxrow"><span>On</span><div className="row" style={{ gap: 8 }}><select aria-label="Day" className="input" style={{ width: 110 }} value={day} onChange={(e) => setDay(+e.target.value)}>{[1, 2, 3, 4, 5, 6, 0].map((d) => <option key={d} value={d}>{DAYS[d]}</option>)}</select><input aria-label="Time" className="input" type="time" style={{ width: 120 }} value={time} onChange={(e) => setTime(e.target.value)} /></div></div>
              <div className="sxrow"><span title="Every issue follows this; you change it per issue">Sections</span><CheckChips label="Sections" options={SECTIONS.map((x) => ({ value: x, label: x }))} value={sections} onChange={setSections} /></div>
              <div className="sxrow"><span title="Optional. Empty: your Claude picks from your recent pages and posts">First topic</span><input aria-label="First topic" className="input" placeholder="Write your topic" value={topic} onChange={(e) => setTopic(e.target.value)} /></div>
              <div className="sxrow"><span /><div className="nltopics">{TOPICS.map((x) => <button key={x.title} type="button" className={`nltopic${topic === x.text ? " on" : ""}`} onClick={() => setTopic(x.text)}><b>{x.title}</b><span className="tiny dim">{x.from}</span></button>)}</div></div>
          </div>
          <PinnedBar note={!ok ? (name.trim().length > 1 ? "Pick at least one section" : "Name it to start") : undefined}>
            <Link className="btn ghost" href="/newsletter">Cancel</Link>
            <button className="btn primary" disabled={!ok} title="Your Claude drafts issue #1; you review it before anything is scheduled" onClick={() => void withCredits("newsletter.research", create)}>Create and draft issue #1<CreditTag action="newsletter.research" /></button>
          </PinnedBar>
        </>}
      </div>
    </AgentPage>
  );
}
