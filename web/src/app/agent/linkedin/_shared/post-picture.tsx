"use client";
import { tx, t } from "@/lib/i18n";
// A LinkedIn post's picture in the new screens (was the old app's PostInfographic): the current version as made by
// the picture maker (one picture, or the slides side by side), or a line while it's being made. Pictures from the old
// drawn editor aren't redrawn here: the line says to open them in Pictures.
import { useGtm } from "@/lib/gtm";

export function PostPicture({ id, width }: { id: string; width: number }) {
  const g = useGtm(); const x = g.social.infographics?.find((i) => i.id === id);
  if (!x) return null;
  const note = (localT: string) => <div className="flex items-center justify-center rounded-lg bg-background-secondary-default text-body-2-regular text-text-secondary" style={{ width, height: Math.round((width * 1350) / 1080 * 0.4) }}>{tx(localT)}</div>;
  if (!x.v2) return note(t("Made in the old picture editor · open it in Pictures"));
  const v = x.versions?.[x.cur ?? (x.versions.length - 1)];
  if (!v) return note(x.making && x.making.state !== "failed" ? t("Picture being made…") : t("Picture not made yet"));
  const sw = v.keys.length > 1 ? Math.round(width * 0.78) : width;
  return (
    <div className="flex flex-nowrap gap-1.5 overflow-x-auto">
      {/* eslint-disable-next-line @next/next/no-img-element -- our own stored picture */}
      {v.keys.map((k, n) => <img key={k} src={`/api/infographics/file?k=${encodeURIComponent(k)}`} alt={v.keys.length > 1 ? t("Slide {value1}", { value1: n + 1 }) : x.title} width={sw} className="block h-auto flex-none rounded-lg" />)}
    </div>
  );
}
