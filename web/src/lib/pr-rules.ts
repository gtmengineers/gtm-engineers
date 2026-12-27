// PR & Media rules shared by the browser store (lib/pr.tsx) and the server (pipeline/pr/answers.ts).
/** The opt-out line at the foot of every pitch, follow-up and answer. It can't be removed. */
export const OPT_OUT = "Not the right fit? Reply \"no more\" and I won't email you again.";
/** Answers to journalist requests stay short. */
export const ANSWER_MAX_WORDS = 150;
/** Pitches stay under 200 words (opening + body), as most journalists ask. */
export const PITCH_MAX_WORDS = 200;
/** Nobody is pitched twice in 30 days. */
export const COOL_DOWN_DAYS = 30;
/** Words of 5+ letters, for "the personal line shares real words with one of their last three articles". */
export const significantWords = (t: string) => new Set(t.toLowerCase().replace(/[^a-z0-9 ]/g, " ").split(/\s+/).filter((w) => w.length >= 5));
/** The article a personal line ties to: two or more shared real words with one of the last three titles, else null. */
export function tiedTo<T extends { title: string }>(articles: T[], opening: string): T | null {
  const o = significantWords(opening);
  return articles.slice(0, 3).find((a) => [...significantWords(a.title)].filter((w) => o.has(w)).length >= 2) ?? null;
}
/** The press desk (its own email address for request digests, journalist requests, replies by BCC) is hidden for now
 *: its mail service isn't on the live server. Flip to true once OPENMAIL_API_KEY is set. */
export const PRESS_DESK_ON = false;
