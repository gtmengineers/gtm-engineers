"use client";
// "Others like you": median reply rate, positive rate, contacts per lead and bounce of other senders in the
// same market, next to this workspace's own. Shown only once 3+ other senders there have 100+ emailed. Used on Results
// and on a list plan.
type N4 = { reply_rate: number; positive_rate: number; pcpl: number | null; bounce_rate: number; emailed: number };
export type Bench = { market: string; senders: number; others: N4; mine: N4 | null; tip: string };
const pc = (x: number) => `${(x * 100).toFixed(x > 0 && x < 0.1 ? 1 : 0)}%`;
const n = (x: number) => x.toLocaleString("en-US");
const per = (x: number | null) => (x ? `1 per ${n(x)}` : "–");

/** `own` (Results) replaces the market figures so the card matches the numbers above it. Yours shows only once `judge`
 *  people are emailed (the same "judged after" limit as the diagnosis); before that a few replies swing every rate. */
export function OthersLikeYou({ b, own, judge = 100 }: { b: Bench; own?: N4 | null; judge?: number }) {
  const all = own ?? b.mine ?? null;
  const me = all && all.emailed >= judge ? all : null;
  const early = all && !me ? `Too early · ${n(all.emailed)} emailed, compared after ${n(judge)}` : null;
  // [label, yours, others, which way is better, hover]
  const items: [string, string, string, boolean | null, string][] = [
    ["Reply rate", me ? pc(me.reply_rate) : "–", pc(b.others.reply_rate), me ? me.reply_rate >= b.others.reply_rate : null, "Tells you about deliverability"],
    ["Positive", me ? pc(me.positive_rate) : "–", pc(b.others.positive_rate), me ? me.positive_rate >= b.others.positive_rate : null, "Tells you about the offer"],
    ["Contacts per lead", me ? per(me.pcpl) : "–", per(b.others.pcpl), me?.pcpl && b.others.pcpl ? me.pcpl <= b.others.pcpl : null, "People emailed per positive reply"],
    ["Bounce", me ? pc(me.bounce_rate) : "–", pc(b.others.bounce_rate), me ? me.bounce_rate <= b.others.bounce_rate : null, "Tells you about the list"],
  ];
  return (
    <div className="card col ob-bench" style={{ gap: 10 }}>
      <span className="row" style={{ gap: 8, alignItems: "baseline", flexWrap: "wrap" }}>
        <span className="tiny dim ob-k">Others like you</span>
        <span className="tag mute" title={b.tip}>{b.market} · {n(b.senders)} senders</span>
      </span>
      <div className="ob-bench-grid">
        {items.map(([label, mine, others, better, tip]) => (
          <div key={label} className="col" style={{ gap: 2 }} title={tip}>
            <span className="tiny dim">{label}</span>
            <span className="small">{early ? <span className="dim" title={early}>Too early</span> : <b style={{ color: better === null ? undefined : better ? "var(--ok)" : "var(--er)" }}>{mine}</b>} <span className="dim">· others {others}</span></span>
          </div>
        ))}
      </div>
    </div>
  );
}
