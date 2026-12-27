// Landing page renderer (lib/lp-render.ts): the lead form (fields, hidden inputs, thanks and ebook delivery) and the form section.
import type { Section } from "../lp";
import { stripHL } from "../abm-lp-tags";
import { layoutOf } from "../lp-layouts";
import { esc, fieldName, lines, link } from "./helpers";
import { E, W, wrap } from "./text";
import type { Ctx } from "./types";

export function formInner(s: Section, c: Ctx, titleKey: string, fieldsKey = "fields", buttonKey = "button", noteKey = "note") {
  const fo = c.o.form ?? { action: "#" };
  // An ebook's form delivers the visitor's edition: the server puts its reader and PDF links on the section.
  if (fo.sent && s.f._read) return `<div class="form"><b>${E(W(s, titleKey, c), c)}</b><div class="ok">Thanks, it’s yours.</div><a class="cta1" href="${esc(link(s.f._read))}" target="_blank" rel="noopener">Read the ${esc(s.f._ed || "playbook")}</a>${s.f._pdf ? `<a class="cta2" style="text-align:center" href="${esc(link(s.f._pdf))}">Download PDF</a>` : ""}</div>`;
  if (fo.sent) return `<div class="form"><b>${E(W(s, titleKey, c), c)}</b><div class="ok">Thanks, we’ve got it. We’ll be in touch shortly.</div></div>`;
  const company = c.o.account?.name;
  const fields = lines(W(s, fieldsKey, c)).slice(0, 8).map((lab0) => {
    const lab = stripHL(lab0);
    const opts = /\(([^)]+\/[^)]+)\)/.exec(lab)?.[1]?.split("/").map((x) => x.trim()).filter(Boolean);
    const name = fieldName(lab), label = esc(lab.replace(/\(.*\)/, "").trim()), email = /email/i.test(lab);
    const val = name === "company" && company ? ` value="${esc(company)}"` : "";
    return opts ? `<label>${label}<select name="${name}" required${fo.disabled ? " disabled" : ""}>${opts.map((x) => `<option>${esc(x)}</option>`).join("")}</select></label>`
      : `<label>${label}<input name="${name}" type="${email ? "email" : "text"}"${email ? ' required autocomplete="email"' : ""} maxlength="5000"${val}${fo.disabled ? " disabled" : ""}></label>`;
  }).join("");
  const hidden = Object.entries(fo.hidden ?? {}).map(([k, x]) => `<input type="hidden" name="${esc(k)}" value="${esc(x)}">`).join("");
  return `<!--lp-form--><form class="form" method="post" action="${esc(fo.action)}"><b>${E(W(s, titleKey, c), c)}</b>${fields}${hidden}<input name="website" tabindex="-1" autocomplete="off" style="position:absolute;left:-9999px" aria-hidden="true"><button class="cta1" type="submit"${fo.disabled ? " disabled" : ""}>${E(W(s, buttonKey, c) || "Send", c)}</button>${W(s, noteKey, c) ? `<div class="nt">${E(W(s, noteKey, c), c)}</div>` : ""}</form><!--/lp-form-->`;
}
export function formSec(s: Section, c: Ctx, side?: Section): string {
  const left = side ? `<div><h2>${E(W(side, "title", c), c)}</h2><ul class="tk">${lines(W(side, "items", c)).map((x) => `<li>${E(x, c)}</li>`).join("")}</ul></div>` : "";
  return wrap(s, c, `sec formsec${side ? "" : " solo"}`, `<div class="in">${left}${layoutOf(s) === "band" ? `<div class="fcard">${formInner(s, c, "title")}</div>` : formInner(s, c, "title")}</div>`, ` id="form"`);
}
