"use client";
// A card is drawn again when its answer is saved. A button pressed at that moment is gone before the press ends, so the
// browser never sends the click and Approve seems to do nothing. The press carries over to the button that took its
// place: only the one with the same id (what it approves, and which version), and only when it's under the pointer.
export function keepPress(id: string) {
  return {
    "data-press": id,
    onPointerDown: (e: { currentTarget: HTMLElement; button: number }) => {
      if (e.button !== 0) return;
      const was = e.currentTarget;
      const end = () => { window.removeEventListener("pointerup", up, true); window.removeEventListener("pointercancel", end, true); };
      const up = (u: PointerEvent) => {
        end();
        if (was.isConnected) return;
        const now = document.elementFromPoint(u.clientX, u.clientY)?.closest<HTMLElement>("[data-press]");
        if (now?.dataset.press === id) now.querySelector("button")?.click();
      };
      window.addEventListener("pointerup", up, true);
      window.addEventListener("pointercancel", end, true);
    },
  };
}
