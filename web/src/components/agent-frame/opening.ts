/** What's left of a new chat's opening once the server keeps the chat: its first saved line is that same greeting, so
 *  it's said once, not twice. An opening with a card (the first-run questions) stays, and so does a greeting
 *  above the person's own first message. */
export function openingLeft<T extends object>(greeting: T[], history: T[]): T[] {
  const first = history[0], only = greeting.length === 1 ? greeting[0] : undefined;
  return first && !("you" in first) && only && !("card" in only) ? [] : greeting;
}
