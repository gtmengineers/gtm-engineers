"use client";
import { t } from "@/lib/i18n";

// Earned mentions for a page Search grew (website pilot step A): the sites and people who should mention
// it, why each, and one draft email each. Every email is approved on its own; at most 10 a week from the warmed
// sending inbox. Demo data for fernway.com/agents/seo; Phase B reads the hand-off from Search.
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { AutoTextarea, Quiet } from "@/components/agent-search/ui";
import { Group, PanelTitle, Primary, Row } from "../../linkedin/_shared/panels";
import { Line } from "../../linkedin/_shared/cards";

type Target = { id: string; who: string; site: string; kind: string; why: string; subject: string; body: string };
const TARGETS: Target[] = [ // data-ok: Phase A fixture for the website pilot
  { id: "m1", who: "Maya Lin, editor", site: "aitoolsfor.marketing", kind: "Resource list", why: "Lists 14 “AI SEO agents”; we're not on it", subject: "An agent for your AI SEO list", body: "Maya, your list of AI SEO agents is the one our customers send us. Ours writes on the customer's own Claude and asks before anything goes live: fernway.com/agents/seo. Happy to send a 2-minute walk-through." },
  { id: "m2", who: "Dan Ortiz", site: "B2B Growth Weekly", kind: "Newsletter", why: "Wrote about approval-first AI content last week", subject: "Approval-first SEO, in practice", body: "Dan, your piece on approval-first AI content matched what we built: every change shows before and after, and rolls back by itself if clicks fall. Would a short case from our own site help a follow-up?" },
  { id: "m3", who: "Priya Raman", site: "searchops.blog", kind: "Guest spot", why: "Takes guest posts on SEO process; cited by Perplexity for “AI SEO workflow”", subject: "Guest post idea: the 28-day page test", body: "Priya, an idea for a guest post: how we test one change per page for 28 days and roll back automatically. Real numbers from our own site, no pitch inside." },
  { id: "m4", who: "Leo Brandt", site: "saasalternatives.io", kind: "AI-cited site", why: "ChatGPT cites it for “Surfer alternative with agents”", subject: "A Surfer alternative with agents", body: "Leo, ChatGPT cites your page on Surfer alternatives. We'd fit there: an SEO agent on the customer's own AI, with approval on every change. Details at fernway.com/agents/seo." },
];

export function MentionsView() {
  const [state, setState] = useState<Record<string, "approved" | "skipped">>({});
  const [open, setOpen] = useState<string | null>("m1");
  const approved = Object.values(state).filter((x) => x === "approved").length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Earn mentions · /agents/seo")} sub={t("From Search · fernway.com kept its gains for 28 days")} right={<Status>{t("{approved} of 10 this week", { approved })}</Status>} />
      <Line>{t("Each email is approved on its own and goes from hello@ (Instantly, warmed). Replies land on Work.")}</Line>
      <Group>
        {TARGETS.map((localText) => (
          <div key={localText.id} className="flex flex-col gap-2 py-2">
            <Row label={<span className="flex flex-col"><span className="text-text-primary">{localText.who} · {localText.site}</span><span className="text-body-2-regular text-text-tertiary">{localText.kind} · {localText.why}</span></span>}>
              {state[localText.id] ? <Status size="sm" tone={state[localText.id] === "approved" ? "good" : "neutral"}>{state[localText.id] === "approved" ? t("Approved · sends 9:10 AM") : t("Skipped")}</Status>
                : <Quiet onClick={() => setOpen(open === localText.id ? null : localText.id)}>{open === localText.id ? t("Hide") : t("Read the email")}</Quiet>}
            </Row>
            {open === localText.id && !state[localText.id] && (
              <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
                <span className="text-body-2-medium text-text-secondary">{localText.subject}</span>
                <AutoTextarea defaultValue={localText.body} aria-label={t("Email")} className="w-full resize-none rounded-xl bg-background-primary-default p-3 text-body-regular text-text-primary outline-none" />
                <div className="flex flex-wrap gap-2"><Primary label={t("Approve this email")} onClick={() => { setState({ ...state, [localText.id]: "approved" }); setOpen(null); }} /><Quiet onClick={() => { setState({ ...state, [localText.id]: "skipped" }); setOpen(null); }}>{t("Skip")}</Quiet></div>
              </div>
            )}
          </div>
        ))}
      </Group>
    </div>
  );
}
