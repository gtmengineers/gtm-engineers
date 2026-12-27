"use client";
import { t } from "@/lib/i18n";
// Live team chat signals: who's here and who's typing, and @mention alerts. They ride the live channel
// every tab already has (lib/data/api.ts onLiveSignal ← /api/live "signal" events ← pg_notify); nothing is stored and
// nothing is sent per keystroke beyond one "typing" every few seconds while someone types.
import { useEffect, useRef, useState } from "react";
import type { ChatSignal } from "@/contracts/frame";
import { onLiveOpen, onLiveSignal } from "@/lib/data/api";
import { runAction } from "@/lib/data/hooks";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { liveCompany } from "./frame-api";

const send = (chatId: string, kind: "here" | "leave" | "typing" | "stop") => { void runAction("frame.chatSignal", { chatId, kind }).catch(() => {}); };
const TYPING_SHOWN_MS = 6000, TYPING_EVERY_MS = 3000;

/** Who else has this chat open, who's typing, and `typed()` for the composer to call on each change. */
export function useChatPresence(chatId: string, me: string): { here: Map<string, string>; typing: string[]; typed: (text: string) => void; sent: () => void } {
  const [here, setHere] = useState(() => new Map<string, string>());
  const [typing, setTyping] = useState(() => new Map<string, string>());
  const timers = useRef(new Map<string, ReturnType<typeof setTimeout>>());
  const lastTyping = useRef(0);
  const live = !!liveCompany();
  useEffect(() => {
    // Wait until we know who we are (the session), then say we're here; again whenever the channel reconnects.
    if (!live || !chatId || !/^[0-9a-f-]{36}$/.test(me)) return;
    send(chatId, "here");
    const offOpen = onLiveOpen(() => send(chatId, "here"));
    const leave = () => send(chatId, "leave");
    window.addEventListener("pagehide", leave);
    const off = onLiveSignal((s: ChatSignal) => {
      if (s.chat !== chatId || s.user === me) return;
      if (s.kind === "here") setHere((m) => { if (m.has(s.user)) return m; send(chatId, "here"); /* so the newcomer sees us too */ return new Map(m).set(s.user, s.name); });
      if (s.kind === "leave") { setHere((m) => { const n = new Map(m); n.delete(s.user); return n; }); setTyping((m) => { const n = new Map(m); n.delete(s.user); return n; }); }
      if (s.kind === "typing") {
        setHere((m) => (m.has(s.user) ? m : new Map(m).set(s.user, s.name)));
        setTyping((m) => new Map(m).set(s.user, s.name));
        clearTimeout(timers.current.get(s.user));
        timers.current.set(s.user, setTimeout(() => setTyping((m) => { const n = new Map(m); n.delete(s.user); return n; }), TYPING_SHOWN_MS)); // ui-timer: "typing…" fades if no word follows
      }
      if (s.kind === "stop") setTyping((m) => { const n = new Map(m); n.delete(s.user); return n; });
    });
    return () => { off(); offOpen(); leave(); window.removeEventListener("pagehide", leave); for (const t of timers.current.values()) clearTimeout(t); };
  }, [chatId, me, live]);
  return {
    here, typing: [...typing.values()],
    typed: (text) => { if (!live || !text.trim()) return; const now = Date.now(); if (now - lastTyping.current > TYPING_EVERY_MS) { lastTyping.current = now; send(chatId, "typing"); } },
    sent: () => { if (!live) return; lastTyping.current = 0; send(chatId, "stop"); },
  };
}

type Desktop = { notify?: (title: string, body: string) => Promise<unknown> };
/** @mentions of me, wherever I am in the app: a toast here, and the Mac app's notification (or the browser's, if the tab is hidden and notifications are allowed). */
export function useMentionAlerts(me: string) {
  useEffect(() => {
    if (!liveCompany() || !me) return;
    return onLiveSignal((s) => {
      if (s.kind !== "mention" || s.to !== me) return;
      const title = t("{value1} mentioned you", { value1: s.name }), body = s.text ?? "";
      toast(title, { description: body.slice(0, 140), status: "information" });
      const d = (window as unknown as { gtmDesktop?: Desktop }).gtmDesktop;
      if (d?.notify) void d.notify(title, body).catch(() => {});
      else if (document.hidden && typeof Notification !== "undefined" && Notification.permission === "granted") new Notification(title, { body });
    });
  }, [me]);
}
