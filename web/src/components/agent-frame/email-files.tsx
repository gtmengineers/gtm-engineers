"use client";
import { t, tx, msg } from "@/lib/i18n";
// Settings › Email and files: the install's own email server (SMTP with presets, Send test email) and
// file storage (this computer's folder, or any S3-compatible bucket). Set once by whoever runs the install.
import { useEffect, useState } from "react";
import { Done, Group, Line, LoadFailed, Primary, Row, Skeleton, Status, Warn } from "./ui";

type Preset = { key: string; name: string; host: string; port: number; user: string; note: string; help: string };
type View = {
  canSet: boolean; presets: Preset[]; said?: string; error?: string;
  email: { ready: boolean; how: "smtp" | "env" | null; host: string; port: number; user: string; from: string; hasPass: boolean };
  files: { how: "bucket" | "env" | "folder"; endpoint: string; region: string; bucket: string; id: string; hasSecret: boolean; folder: boolean; desktop: boolean };
};
const BUCKETS = [
  { name: "Cloudflare R2", endpoint: "https://<account id>.r2.cloudflarestorage.com", region: "auto", note: msg("10 GB free, no fees to show pictures. R2 › Manage API tokens."), help: "https://developers.cloudflare.com/r2/api/tokens/" },
  { name: "AWS S3", endpoint: "https://s3.us-east-1.amazonaws.com", region: "us-east-1", note: msg("IAM user with access to one bucket."), help: "https://docs.aws.amazon.com/AmazonS3/latest/userguide/create-bucket-overview.html" },
  { name: "Backblaze B2", endpoint: "https://s3.us-west-004.backblazeb2.com", region: "us-west-004", note: msg("Application key with access to one bucket."), help: "https://www.backblaze.com/docs/cloud-storage-s3-compatible-api" },
  { name: "DigitalOcean Spaces", endpoint: "https://nyc3.digitaloceanspaces.com", region: "nyc3", note: msg("Spaces access key."), help: "https://docs.digitalocean.com/products/spaces/how-to/manage-access/" },
];
const input = "h-9 min-w-0 flex-1 rounded-lg border border-border-primary bg-background-primary px-3 text-body-regular text-text-primary";

async function post(body: Record<string, unknown>): Promise<View & { ok?: boolean }> {
  const r = await fetch("/api/install", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  return r.json().catch(() => ({ error: t("Couldn't save") }));
}

export function EmailFiles() {
  const [v, setV] = useState<View | null>(null); const [failed, setFailed] = useState(false);
  const load = () => { setFailed(false); void fetch("/api/install", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => j?.email && setV(j)).catch(() => setFailed(true)); };
  useEffect(load, []); // eslint-disable-line react-hooks/exhaustive-deps
  if (!v) return failed ? <LoadFailed what={t("email and files")} onRetry={load} /> : <Skeleton rows={2} />;
  return (<><EmailPart v={v} set={setV} /><FilesPart v={v} set={setV} /></>);
}

function EmailPart({ v, set }: { v: View; set: (v: View) => void }) {
  const [f, setF] = useState({ host: v.email.host, port: String(v.email.port || 465), user: v.email.user, pass: "", from: v.email.from });
  const [preset, setPreset] = useState<Preset | null>(v.presets.find((p) => p.host === v.email.host) ?? null);
  const [say, setSay] = useState(""); const [busy, setBusy] = useState("");
  const pick = (p: Preset) => { setPreset(p); setF((x) => ({ ...x, host: p.host, port: String(p.port), user: x.user || "" })); setSay(""); };
  const run = async (action: string) => {
    setBusy(action); setSay("");
    const j = await post({ action, ...f, port: Number(f.port) });
    setBusy("");
    if (j.error) return setSay(j.error);
    if (j.said) setSay(j.said);
    if (j.email) { set(j); if (action === "email.save") setSay(t("Saved. Invites, alerts and reports now go by email.")); }
  };
  const edit = v.canSet;
  return (
    <Group title={t("Email")}>
      {v.email.ready && v.email.how === "smtp" && <Done>{t("Sending through {value1} as {value2}", { value1: v.email.host, value2: v.email.from })}</Done>}
      {v.email.ready && v.email.how === "env" && <Done>{t("Set up on the server")}</Done>}
      {!v.email.ready && <Warn>{t("No email yet: invites show a Copy invite link button, and alerts and reports stay in the app.")}</Warn>}
      {!edit ? <Line>{t("Only the person who set up this install can change it.")}</Line> : (
        <>
          <div className="flex flex-wrap gap-2" role="group" aria-label={t("Email service")}>
            {v.presets.map((p) => (
              <button key={p.key} type="button" onClick={() => pick(p)} aria-pressed={preset?.key === p.key}
                className={`rounded-full border px-3 py-1 text-body-2-medium ${preset?.key === p.key ? "border-border-brand bg-background-secondary-default text-text-primary" : "border-border-primary text-text-secondary hover:text-text-primary"}`}>{p.name}</button>
            ))}
          </div>
          {preset && <Line className="text-body-2-regular">{tx(preset.note ?? "")} <a href={preset.help} target="_blank" rel="noopener noreferrer" className="text-text-primary underline-offset-2 hover:underline">{t("How")}</a></Line>}
          <Row label={t("Server")}>
            <div className="flex w-full flex-wrap gap-2 pb-3 ps-3 pe-3">
              <input className={input} aria-label={t("Host")} placeholder={"smtp.gmail.com"} value={f.host} onChange={(e) => setF({ ...f, host: e.target.value })} />
              <input className={`${input} max-w-24 flex-none`} aria-label={t("Port")} inputMode="numeric" value={f.port} onChange={(e) => setF({ ...f, port: e.target.value })} />
            </div>
          </Row>
          <Row label={t("Sign-in")}>
            <div className="flex w-full flex-wrap gap-2 pb-3 ps-3 pe-3">
              <input className={input} aria-label={t("User")} autoComplete="off" placeholder={preset?.user ?? t("User")} value={f.user} onChange={(e) => setF({ ...f, user: e.target.value })} />
              <input className={input} aria-label={t("Password")} type="password" autoComplete="new-password" placeholder={v.email.hasPass ? t("Saved · type to change") : t("Password or app password")} value={f.pass} onChange={(e) => setF({ ...f, pass: e.target.value })} />
            </div>
          </Row>
          <Row label={t("From")}>
            <div className="flex w-full gap-2 pb-3 ps-3 pe-3">
              <input className={input} aria-label={t("From")} placeholder={t("Your name <you@yourcompany.com>")} value={f.from} onChange={(e) => setF({ ...f, from: e.target.value })} />
            </div>
          </Row>
          <div className="flex flex-wrap items-center gap-2">
            <Primary compact variant="secondary" label={t("Send test email")} busy={busy === "email.test"} disabled={!!busy || !f.host} onClick={() => void run("email.test")} />
            <Primary compact label={t("Save email")} busy={busy === "email.save"} disabled={!!busy || !f.host} onClick={() => void run("email.save")} />
            {v.email.how === "smtp" && <Primary compact variant="ghost" label={t("Turn off email")} disabled={!!busy} onClick={() => void run("email.clear")} />}
          </div>
          <Status className="text-body-2-regular text-text-secondary">{tx(say)}</Status>
        </>
      )}
    </Group>
  );
}

function FilesPart({ v, set }: { v: View; set: (v: View) => void }) {
  const [f, setF] = useState({ endpoint: v.files.endpoint, region: v.files.region, bucket: v.files.bucket, id: v.files.id, secret: "" });
  const [open, setOpen] = useState(v.files.how === "bucket");
  const [say, setSay] = useState(""); const [busy, setBusy] = useState("");
  const run = async (action: string) => {
    setBusy(action); setSay("");
    const j = await post({ action, ...f });
    setBusy("");
    if (j.error) return setSay(j.error);
    if (j.said) setSay(j.said);
    if (j.files) set(j);
  };
  const where = v.files.how === "bucket" ? t("In your file storage ({value1})", { value1: v.files.bucket }) : v.files.how === "env" ? t("In the file storage your team set up") : v.files.desktop ? t("On this computer") : t("On the computer that runs GTM Engineers");
  return (
    <Group title={t("Files")} action={v.canSet && !open ? <Primary compact variant="secondary" label={t("Use online file storage")} onClick={() => setOpen(true)} /> : undefined}>
      <Done>{tx(where)}</Done>
      {v.files.how === "folder" && <Line className="text-body-2-regular">{t("Pictures, PDFs and videos you add or make.")} {v.files.desktop ? t("Pages you publish need online file storage so their pictures show when this computer is off.") : t("Back these up with the rest of your data.")}</Line>}
      {open && v.canSet && (
        <>
          <div className="flex flex-wrap gap-2" role="group" aria-label={t("File storage service")}>
            {BUCKETS.map((b) => (
              <button key={b.name} type="button" onClick={() => { setF({ ...f, endpoint: b.endpoint, region: b.region }); setSay(b.note); }}
                className="rounded-full border border-border-primary px-3 py-1 text-body-2-medium text-text-secondary hover:text-text-primary">{b.name}</button>
            ))}
          </div>
          <Row label={t("Bucket")}>
            <div className="flex w-full flex-wrap gap-2 pb-3 ps-3 pe-3">
              <input className={input} aria-label={t("Address")} placeholder="https://….r2.cloudflarestorage.com" value={f.endpoint} onChange={(e) => setF({ ...f, endpoint: e.target.value })} />
              <input className={`${input} max-w-36 flex-none`} aria-label={t("Region")} placeholder={t("auto")} value={f.region} onChange={(e) => setF({ ...f, region: e.target.value })} />
              <input className={`${input} max-w-48`} aria-label={t("Bucket name")} placeholder={t("Bucket name")} value={f.bucket} onChange={(e) => setF({ ...f, bucket: e.target.value })} />
            </div>
          </Row>
          <Row label={t("Key")}>
            <div className="flex w-full flex-wrap gap-2 pb-3 ps-3 pe-3">
              <input className={input} aria-label={t("Key ID")} autoComplete="off" placeholder={t("Access key ID")} value={f.id} onChange={(e) => setF({ ...f, id: e.target.value })} />
              <input className={input} aria-label={t("Secret")} type="password" autoComplete="new-password" placeholder={v.files.hasSecret ? t("Saved · type to change") : t("Secret access key")} value={f.secret} onChange={(e) => setF({ ...f, secret: e.target.value })} />
            </div>
          </Row>
          <div className="flex flex-wrap items-center gap-2">
            <Primary compact variant="secondary" label={t("Check file storage")} busy={busy === "files.test"} disabled={!!busy || !f.bucket} onClick={() => void run("files.test")} />
            <Primary compact label={t("Save file storage")} busy={busy === "files.save"} disabled={!!busy || !f.bucket} onClick={() => void run("files.save")} />
            {v.files.how === "bucket" && <Primary compact variant="ghost" label={t("Keep files on this computer")} disabled={!!busy} onClick={() => void run("files.clear")} />}
          </div>
        </>
      )}
      <Status className="text-body-2-regular text-text-secondary">{tx(say)}</Status>
    </Group>
  );
}
