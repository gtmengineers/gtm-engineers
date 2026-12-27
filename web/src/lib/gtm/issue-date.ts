/** The next `day` of the week strictly after `from`. */
export const nextDay = (from: Date, day: number) => { const d = new Date(from); d.setDate(d.getDate() + ((day - d.getDay() + 7) % 7 || 7)); return d; };
/** When the next issue goes out: the first day in the rhythm after the last one, never in the past. Twice a week is the
 *  chosen day and three days later. */
export function nextIssueDate(last: Date, now: Date, cadence: string, day: number): Date {
  if (cadence === "twice a week") {
    const from = last < now ? now : last; const [a, b] = [nextDay(from, day), nextDay(from, (day + 3) % 7)];
    return a < b ? a : b;
  }
  const gap = cadence === "weekly" ? 7 : cadence === "monthly" ? 28 : 14;
  let d = new Date(last); d.setDate(d.getDate() + gap); if (d < now) d = nextDay(now, day);
  return nextDay(new Date(d.getTime() - 86400000), day);
}
