/** A line of chat Markdown as plain words for a one-line preview: link text without its address, no bold or code marks,
 *  no list bullets or table bars, one space between words (Past chats showed "**…**" and
 *  "[draft](/agent?open=…)", and a line cut mid-link "[topic calendar](/agen"; the plan card's step notes did the same). */
export function plainText(s: string): string {
  return (s ?? "")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    // A line cut mid-link (the server keeps 150 characters): "[topic calendar](/agen" → "topic calendar", "[Open th" → "Open th".
    .replace(/!?\[([^\]]*)\]\([^)]*$/, "$1")
    .replace(/!?\[([^\]]*)$/, "$1")
    // Quote marks ("> ").
    .replace(/(^|\s)> /g, "$1")
    .replace(/\*\*|__|`/g, "")
    .replace(/(^|\s)#{1,6} /g, "$1")
    .replace(/(^|\s)[-*] /g, "$1")
    .replace(/\s*\|\s*/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}
