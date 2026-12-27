"use client";
import { msg, t, tx } from "@/lib/i18n";

// Make ads: one large view with four starts — like an ad from the library, from my website, from my
// words, one message in every size — then Ideas (review 1), Pictures with checks (review 2), Approved. Every make button
// shows its price beside it. Plus the Ad variants artifact (one creative: sizes, versions, checks, recipe).
import { RiCheckLine, RiDownloadLine, RiErrorWarningLine, RiLoader4Line, RiMagicLine, RiMore2Fill, RiPencilLine, RiRefreshLine } from "@remixicon/react";
import { createContext, useContext, useState, type ReactNode } from "react";
import { runAction, Status, useFrame, useView, ViewSkeleton } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Group, Primary, Row, StepLine, Tabs, Toggle } from "../../linkedin/_shared/panels";
import { PanelTitle } from "../../linkedin/_shared/panels";
import { Line, Warn } from "../../linkedin/_shared/cards";
import { postMsgs } from "../../linkedin/_shared/chat";
import { runFlow } from "../../linkedin/_shared/patterns";
import { Ad, type AdRatio } from "../../linkedin/_shared/visuals";
import type { CrIdea } from "@/contracts/creatives";
import { LibTile } from "./lib-tile";
import { walletOn } from "@/lib/mode";

const STEPS = [msg("Start"), msg("Ideas"), msg("Pictures"), msg("Approved")];

/** Shown on phones over any large view: you can pick and approve here, edit on a bigger screen. */
export function PhoneNote() {
  return <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary lg:hidden">{t("Edit on a bigger screen. Here you can pick and approve.")}</p>;
}

/** A view's opening: the shared calm panel title (generic names become a quiet label, the frame header names the view). */
export function ViewHead({ title, sub, right, keepRight }: { title: ReactNode; sub?: ReactNode; right?: ReactNode; keepRight?: boolean }) {
  // In a header-menu view the pill names it and the focus line says the numbers: no second title.
  const inView = useContext(InView);
  if (inView) return keepRight && right ? <div className="flex flex-wrap items-center gap-2">{right}</div> : null;
  return <PanelTitle title={title} sub={sub} right={right} />;
}

/** A demo button that turns into its done line when clicked (the demo's pictures are drawn, not files: nothing is
 *  made, sent or charged). With no variant it's a quiet text button; children go before the label (an icon). */
export function Then({ label, done, variant, price, undo, children }: { label: string; done: ReactNode; variant?: "primary" | "secondary" | "ghost"; price?: string; undo?: boolean; children?: ReactNode }) {
  const [on, setOn] = useState(false);
  if (on) return <Done onUndo={undo ? () => setOn(false) : undefined}>{done}</Done>;
  return variant ? <Primary label={tx(label)} price={price} variant={variant} onClick={() => setOn(true)} /> : <Quiet onClick={() => setOn(true)}>{children}{tx(label)}</Quiet>;
}

/** True inside a header-menu view (?view=): galleries use their roomy layout and drop their own title. */
export const InView = createContext(false);

export const STARTS = [ // data-ok: the four ways to start (UI choices, not data)
  { k: "library", t: msg("Like an ad from the library"), s: msg("Its layout and feel, never their words") },
  { k: "website", t: msg("From my website"), s: "fernway.io + up to 3 competitors" },
  { k: "words", t: msg("From my words"), s: msg("What it's about, headline, button") },
  { k: "set", t: msg("One message, every size"), s: msg("2–6 angles × LinkedIn, Meta, Google") },
];

export function MakeAds({ variant = "start" }: { variant?: string }) {
  const { openArtifact } = useFrame();
  const at = ["start", "library", "words", "set", "research", "research-failed"].includes(variant) ? 0 : variant.startsWith("ideas") ? 1 : variant === "approved" || variant === "waiting" ? 3 : 2;
  const [picked, setPicked] = useState(variant === "library" ? "library" : variant === "words" ? "words" : variant === "set" ? "set" : "");
  const sub = at === 0 ? "Pick how to start. Making pictures asks first, with the price." : "SOC 2 in a day · Fernway CLM";
  const right = at === 0 ? (picked ? <Primary label={picked === "set" ? t("Make 12 pictures") : t("Make 6 pictures")} price={picked === "set" ? "$0.12" : "$0.06"} onClick={() => openArtifact(picked === "website" ? "make:research" : "make:running", { expand: true })} /> : undefined)
    : at === 1 ? <Primary label={t("Approve 3 ideas")} onClick={() => { void runAction("creatives.approve", { what: "ideas" }); return postMsgs([{ from: "creatives", say: "3 ideas approved. Next: make 6 pictures for $0.06 (GPT Image, from your wallet)." }]); }} />
    : at === 2 ? <Primary label={t("Approve 3 pictures")} onClick={() => { void runAction("creatives.approve", { what: "pictures" }); }} />
    : <Then label={t("Download all")} variant="secondary" done={t("In the demo there's no file to save")} />;
  return (
    <div className="flex flex-col gap-5">
      <ViewHead title={at === 0 ? t("Make ads") : "Make ads · SOC 2 in a day"} sub={sub} right={right} keepRight />
      <StepLine steps={STEPS} at={at} />
      <PhoneNote />
      {at === 0 && <Start variant={variant} picked={picked} setPicked={setPicked} />}
      {at === 1 && <Ideas variant={variant} />}
      {at === 2 && <Pictures variant={variant} />}
      {at === 3 && <Approved waiting={variant === "waiting"} />}
    </div>
  );
}

function Start({ variant, picked, setPicked }: { variant: string; picked: string; setPicked: (k: string) => void }) {
  const { openArtifact } = useFrame();
  const M = useView("creatives.maker").data?.summary;
  if (!M) return <ViewSkeleton />;
  if (variant === "research") return (
    <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-5">
      <p className="flex items-center gap-2 text-body-medium text-text-primary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{"Reading fernway.io and 3 competitors' live ads · about 20 s"}</p>
      {["fernway.io · 14 pages", "ironclad.com · 9 live ads", "linksquares.com · 6 live ads", "spotdraft.com · reading…"].map((r, i) => <p key={r} className="flex items-center gap-2 ps-6 text-body-2-regular text-text-secondary">{i < 3 ? <RiCheckLine className="size-4 text-text-secondary" aria-hidden /> : <RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />}{r}</p>)}
      <p className="ps-6 text-body-2-regular text-text-tertiary">{t("$0.03 · you can leave; it keeps going")}</p>
    </div>
  );
  if (variant === "research-failed") return <Warn>{"fernway.io didn't answer. Start from your words instead, or"} <b className="font-medium">{t("Try again · $0.02")}</b></Warn>;
  return (
    <>
      <div role="radiogroup" aria-label={t("Start from")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {STARTS.map((s) => (
          <button key={s.k} type="button" role="radio" onClick={() => setPicked(s.k)} aria-checked={picked === s.k}
            className={cx("flex min-h-[56px] cursor-pointer items-center gap-3 border-b border-separator-border py-2.5 pe-3 text-start last:border-b-0", picked === s.k && "font-medium")}>
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{tx(s.t)}</span><span className="text-body-2-regular text-text-tertiary">{tx(s.s)}</span></span>
            <span aria-hidden className={cx("size-4 shrink-0 rounded-full border", picked === s.k ? "border-[5px] border-text-primary" : "border-border-button-default")} />
          </button>
        ))}
      </div>
      {picked === "library" && (
        <div className="grid gap-4 @3xl:grid-cols-[240px_1fr]">
          <div className="flex flex-col gap-2"><LibTile ad={M.chartStart} /><p className="text-body-2-regular text-text-tertiary">{t("Layout and feel only, never their words.")}</p></div>
          <WordsForm />
        </div>
      )}
      {picked === "words" && <WordsForm />}
      {!picked && (
        <section className="flex flex-col gap-2">
          <p className="px-1 text-body-medium text-text-secondary">{t("Proven in your category this week")}</p>
          <div className="grid grid-cols-3 gap-3 @3xl:grid-cols-6">{M.proven.map((a) => <button key={a.id} type="button" onClick={() => setPicked("library")} className="text-start"><LibTile ad={a} /><span className="block truncate px-0.5 pt-1 text-caption-1-regular text-text-tertiary">{a.company} · {a.stage}</span></button>)}</div>
        </section>
      )}
      {picked === "website" && (
        <Group title={t("From my website")}>
          <Row label={t("Site")} value="fernway.io" />
          <Row label={t("Competitors")} sub={t("Up to 3 · their live ads are read")} value={t("ironclad.com · linksquares.com · spotdraft.com")} />
          <Row label={t("Research")} sub={t("Buyers' words from reviews, competitors' live ads")} value={<Primary label={t("Read them")} price="$0.03" variant="secondary" onClick={() => openArtifact("make:research", { expand: true })} />} />
        </Group>
      )}
      {picked === "set" && (
        <Group title={t("One message, every size")}>
          <Row label={t("Message")} sub="SOC 2 in a day, not a quarter" />
          <Row label={t("Offer")} sub={t("Book a demo")} />
          <Row label={t("Audience")} sub={t("Legal and ops leads, 50–500 people (ICP)")} />
          <Row label={t("Where it runs")} sub={t("LinkedIn 1:1, 4:5, 1.91:1 · Meta 1:1, 4:5, 9:16 · Google display · newsletter header")} />
          <Row label={t("Angles")} value="3" sub={t("2–6; your AI writes one per angle")} />
        </Group>
      )}
    </>
  );
}

function WordsForm() {
  const [edit, setEdit] = useState(false);
  const [headline, setHeadline] = useState("SOC 2 in a day, not a quarter");
  return (
    <Group title={t("Your words")}>
      <Row label={t("What it's about")} sub="SOC 2 in a day: every contract and DPA in one place" />
      {edit ? (
        <Row label={t("Headline")} sub={<input aria-label={t("Headline")} value={headline} onChange={(e) => setHeadline(e.target.value)} className="mt-1 h-9 w-full rounded-lg px-2.5 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" />} value={<Quiet onClick={() => setEdit(false)}>{t("Done")}</Quiet>} />
      ) : <Row label={t("Headline")} sub={headline} value={<Quiet onClick={() => setEdit(true)}>{t("Edit")}</Quiet>} />}
      <Row label={t("Button")} value={t("Book a demo")} />
      <Row label={t("Picture or 6-second video")} value={t("Picture")} sub={t("Video: $0.40 each (Hailuo)")} />
      <Row label={t("Sizes")} sub={t("LinkedIn 1:1 · LinkedIn 4:5 · Meta 9:16")} value="3" />
      <Row label={t("Versions per size")} value="2" />
      <Row label={t("Pay from")} sub={walletOn() ? t("Wallet ($18.40 left) · or your fal key") : t("Your own account · or your fal key")} value={<span className="text-body-2-regular text-text-tertiary">{t("GPT Image")}</span>} />
    </Group>
  );
}

function Ideas({ variant }: { variant: string }) {
  const M = useView("creatives.maker").data?.summary;
  return M ? <IdeasBody variant={variant} IDEAS={M.ideas} /> : <ViewSkeleton />;
}
function IdeasBody({ variant, IDEAS }: { variant: string; IDEAS: CrIdea[] }) {
  const { openArtifact, openSettings } = useFrame();
  const [on, setOn] = useState(IDEAS.map((i) => (variant === "ideas-done" ? true : i.on)));
  if (variant === "ideas-noai") return (
    <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-5">
      <p className="text-headline-medium text-text-primary">{t("Connect your AI to write 5 ad ideas")}</p>
      <Line>{t("Pictures don't need it; ideas and words do. Starting from the library or your own words still works.")}</Line>
      <div className="flex flex-wrap gap-2"><Primary label={t("Connect Claude")} onClick={() => openSettings("ai")} /><Primary label={t("Connect ChatGPT")} variant="secondary" onClick={() => openSettings("ai")} /><Primary label={t("Start from my words")} variant="ghost" onClick={() => openArtifact("make:words", { expand: true })} /></div>
    </div>
  );
  return (
    <div className="grid gap-4 @4xl:grid-cols-[1fr_320px]">
      <Group title={<span>{t("5 ideas · {value1} approved", { value1: on.filter(Boolean).length })}</span>}>
        {IDEAS.map((i, n) => (
          <Row key={i.id} label={i.title} sub={i.why}><Toggle label={t("Approve {title}", { title: i.title })} on={on[n]!} onChange={(v) => setOn(on.map((x, j) => (j === n ? v : x)))} /></Row>
        ))}
      </Group>
      <div className="flex flex-col gap-4">
        <Group title={t("Buyers' own words")}>
          {IDEAS.filter((i) => i.quote).map((i) => <Row key={i.id} label={<span className="italic">“{i.quote}”</span>} sub={t("G2 and Capterra reviews")} />)}
        </Group>
        <Group title={t("Competitors' live ads")}>
          <Row label={t("ironclad.com · 9 ads")} sub={t("“AI contract management” in 7 of 9")} />
          <Row label={t("linksquares.com · 6 ads")} sub={t("Analyst award, demo offer")} />
          <Row label={t("spotdraft.com · 4 ads")} sub={t("“Close deals faster”")} />
        </Group>
      </div>
    </div>
  );
}

function Pictures({ variant }: { variant: string }) {
  const [ok, setOk] = useState<Set<number>>(new Set([0, 2, 4]));
  const [menu, setMenu] = useState<number | null>(null);
  // "Change in plain words" opens a line under the picture: say the change, it's made again with that change.
  const [editing, setEditing] = useState<number | null>(null);
  const [said, setSaid] = useState("");
  const PICS = useView("creatives.maker").data?.summary.pics;
  const running = variant === "running";
  if (!PICS) return <ViewSkeleton />;
  const groups = [...new Set(PICS.map((p) => p.idea))];
  return (
    <div className="flex flex-col gap-5">
      {running && <div className="flex flex-col gap-1.5 rounded-xl bg-background-secondary-default px-3 py-2.5"><p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Making 6 pictures · 2 of 6 · about 30 s each · GPT Image")}</p><span className="block h-1 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full w-1/3 rounded-full bg-accent-500" /></span></div>}
      {variant === "model-failed" && <Warn>{t("The picture maker (GPT Image) didn't answer for 2 pictures.")} <b className="font-medium">{t("Try again · $0.02")}</b> {t("· or the backup (Seedream) · $0.03")}</Warn>}
      {variant === "rate-cap" && <Warn>{t("That's 40 pictures this hour. More in 12 minutes.")}</Warn>}
      {variant === "stopped" && <Warn>{t("It stopped before it finished (3 of 5 pictures made).")} <b className="font-medium">{t("Make the other 2 · $0.02")}</b></Warn>}
      <div className="flex flex-col gap-6">
      {groups.map((g, gi) => (
        <section key={g} className="flex min-w-0 flex-col gap-2">
          {/* One row per idea: its name, its pictures, and one "Make 3 more" for the row. */}
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1 px-1"><h3 className="text-body-medium text-text-primary">{g}</h3><span className="text-body-2-regular text-text-tertiary">{t("LinkedIn 4:5 · 2 versions")}</span><span className="ms-auto"><Then label={t("Make 3 more")} price="$0.03" variant="secondary" done={t("Making 3 more · about 30 s each")} /></span></div>
          <div className="grid grid-cols-2 gap-3 @3xl:grid-cols-4">
            {PICS.map((p, i) => ({ p, i })).filter(({ p }) => p.idea === g).map(({ p, i }) => {
              const pending = running && i >= 2;
              const failSpell = p.check === "spelling";
              const failModel = variant === "model-failed" && gi === 2;
              return (
                <figure key={i} className="flex flex-col gap-1.5">
                  {pending || failModel ? <div className="flex aspect-[4/5] items-center justify-center rounded-lg bg-background-secondary-default text-body-2-regular text-text-tertiary">{failModel ? <span className="flex flex-col items-center gap-1 px-3 text-center"><RiErrorWarningLine className="size-5 text-text-secondary" aria-hidden />{t("Didn't make")}</span> : <RiLoader4Line className="size-5 animate-spin motion-reduce:animate-none" aria-label={t("Making")} />}</div> : (
                    <div className="group/pic relative">
                      {/* Click the ad to pick it; the tick sits on the ad. Change in plain words and Remix live in the ⋯ menu. */}
                      <button type="button" aria-pressed={ok.has(i)} disabled={failSpell} title={failSpell ? t("Fix the spelling first") : ok.has(i) ? t("Picked · click to unpick") : t("Click to pick · spelling, brand color and logo checked")}
                        onClick={() => setOk((s) => { const n = new Set(s); if (n.has(i)) n.delete(i); else n.add(i); return n; })}
                        className={cx("relative block w-full cursor-pointer overflow-hidden rounded-lg disabled:cursor-default", ok.has(i) && "ring-2 ring-inset ring-text-primary")}>
                        <Ad ad={p.ad} ratio="4:5" />
                        <span aria-hidden className={cx("absolute top-2 left-2 flex size-6 items-center justify-center rounded-full shadow-xs", ok.has(i) ? "bg-text-primary text-background-primary-default" : "bg-white/85 text-transparent ring-1 ring-black/10")}><RiCheckLine className="size-4" /></span>
                      </button>
                      <span className="absolute top-2 right-2 opacity-0 transition-opacity group-hover/pic:opacity-100 focus-within:opacity-100 max-sm:hidden [@media(hover:none)]:opacity-100">
                        <button type="button" aria-label={t("More for this picture")} aria-expanded={menu === i} onClick={() => setMenu(menu === i ? null : i)} className="flex size-8 cursor-pointer items-center justify-center rounded-full bg-white/90 text-[#1b1b1a] shadow-xs ring-1 ring-black/10 max-lg:size-11"><RiMore2Fill className="size-4 rotate-90" aria-hidden /></button>
                        {menu === i && (
                          <span role="menu" className="absolute end-0 top-full z-10 mt-1 flex w-48 flex-col rounded-xl bg-background-primary-default p-1 shadow-lg ring-1 ring-separator-border">
                            {([["Change in plain words", "Draw a box, say the change", RiPencilLine], ["Remix", "Same idea, new picture", RiRefreshLine]] as const).map(([l, h, I]) => (
                              <button key={l} type="button" role="menuitem" onClick={() => { setMenu(null); if (l === "Change in plain words") { setEditing(i); setSaid(""); } }} title={h} className="flex min-h-10 cursor-pointer items-center gap-2 rounded-lg px-2.5 text-start text-body-regular text-text-primary hover:bg-background-secondary-hover"><I className="size-4 text-foreground-icon-secondary" aria-hidden />{tx(l)}<span className="ms-auto text-[12px] text-text-tertiary tabular-nums">$0.01</span></button>
                            ))}
                          </span>
                        )}
                      </span>
                    </div>
                  )}
                  {editing === i && (
                    <figcaption className="flex flex-col gap-1.5">
                      <input aria-label={t("Say the change")} value={said} onChange={(e) => setSaid(e.target.value)} placeholder={t("Say the change, e.g. make the headline shorter")} className="h-9 w-full rounded-lg px-2.5 text-body-2-regular ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" />
                      <span className="flex items-center gap-1"><Primary label={t("Change it")} price="$0.01" variant="secondary" onClick={() => setEditing(null)} /><Quiet onClick={() => setEditing(null)}>{t("Cancel")}</Quiet></span>
                    </figcaption>
                  )}
                  {failSpell && !pending && !failModel && (
                    <figcaption className="flex flex-col items-start gap-1"><span className="text-body-2-regular text-text-secondary">{t("Spelling check failed (“Complience”)")}</span><Then label={t("Make it again")} price="$0.01" variant="secondary" done={t("Made again · spelling OK")} /></figcaption>
                  )}
                </figure>
              );
            })}
          </div>
        </section>
      ))}
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("{value1} picked · approving sends them to Approved creatives. Audience and budget are set in Ads.", { value1: ok.size })}</p>
    </div>
  );
}

function Approved({ waiting }: { waiting?: boolean }) {
  const PICS = useView("creatives.maker").data?.summary.pics;
  if (!PICS) return <ViewSkeleton />;
  return (
    <div className="flex flex-col gap-4">
      {waiting ? <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{"Waiting for Marcus to approve 3 pictures since 11:20 AM · reminded tomorrow 9:00"}</p> : <Done>{t("3 approved · in Approved creatives (LinkedIn, Meta)")}</Done>}
      <div className="grid grid-cols-3 gap-3 @3xl:max-w-[720px]">{[0, 2, 4].map((i) => <Ad key={i} ad={PICS[i]!.ad} ratio="4:5" />)}</div>
      <Group title={t("Next")}>
        <Row label={t("Upload paused to Meta")} sub={t("The Ads agent sets audience and budget; nothing spends until you start it")}><Primary label={t("Upload paused to Meta")} variant="secondary" onClick={runFlow("ads", "meta")} /></Row>
        <Row label={t("Make a landing page")} sub={t("Pages · from this message")}><Primary label={t("Make a landing page")} variant="ghost" onClick={runFlow("ads", "ads")} /></Row>
        <Row label={t("Recipe")} sub="Idea · headline · look (Fernway navy) · GPT Image · 4:5 · 2 versions" />
      </Group>
    </div>
  );
}

/** One creative: sizes, versions, checks, facts used, recipe. */
export function AdVariants({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  const [size, setSize] = useState<string>("li-4x5");
  const [ver, setVer] = useState(0);
  const [gone, setGone] = useState(false);
  const M = useView("creatives.maker").data?.summary;
  if (!M) return <ViewSkeleton />;
  const SIZES = M.sizes, PICS = M.pics;
  const s = SIZES.find((x) => x.id === size) ?? SIZES[1]!;
  const ad = PICS[ver === 1 ? 1 : 0]!.ad;
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title="SOC 2 in a day, not a quarter" sub="Picture · 4 sizes · version 2 of 2 · Fernway navy" right={<Primary label={t("Approve")} onClick={() => { void runAction("creatives.approve", { what: "creative", ad, ratio: "4:5", where: "LinkedIn · Meta", kind: "Picture" }); }} />} />
      <Tabs items={SIZES.map((x) => [x.id, x.label] as [string, string])} value={size} onChange={setSize} />
      <div className={cx("mx-auto w-full", s.ratio === "9:16" ? "max-w-[240px]" : s.ratio === "1.91:1" ? "max-w-[520px]" : "max-w-[380px]")}><Ad ad={ad} ratio={s.ratio as AdRatio} /></div>
      <div className="flex items-center gap-2 px-1">
        <span className="text-body-2-regular text-text-tertiary">{t("Versions")}</span>
        {[0, 1].map((v) => <button key={v} type="button" onClick={() => setVer(v)} aria-pressed={ver === v} className={cx("w-12 cursor-pointer overflow-hidden rounded-md ring-inset", ver === v ? "ring-2 ring-accent-500" : "ring-1 ring-separator-border")}><Ad ad={PICS[v]!.ad} ratio="4:5" /></button>)}
        <span className="ms-auto">{gone ? <Done onUndo={() => setGone(false)}>{t("Discarded")}</Done> : <Quiet onClick={() => setGone(true)}>{t("Discard")}</Quiet>}</span>
      </div>
      <Group title={t("Checks")}>
        <Row label={t("Spelling")} value={<Status size="sm">{t("OK")}</Status>} />
        <Row label={t("Brand color")} sub={t("Navy #1e2a5a, coral")} value={<Status size="sm">{t("OK")}</Status>} />
        <Row label={t("Logo")} value={variant === "unchecked" ? <Status size="sm">{t("Not checked")}</Status> : <Status size="sm">{t("OK")}</Status>} />
      </Group>
      <Group title={t("Facts used")}><Row label={t("Passed SOC 2 Type II in November")} sub="Knowledge · fernway.io/security" /></Group>
      <Group title={t("Recipe")}><Row label="Headline · Fernway navy · GPT Image · 4:5" sub={t("Made Dec 4, 2:10 PM · $0.01")} value={<span className="flex gap-1"><Quiet onClick={() => openArtifact("make:words", { expand: true })}><RiMagicLine className="size-4" aria-hidden />{t("Edit words")}</Quiet><Then label={t("Download")} done={t("In the demo there's no file to save")}><RiDownloadLine className="size-4" aria-hidden /></Then></span>} /></Group>
    </div>
  );
}
