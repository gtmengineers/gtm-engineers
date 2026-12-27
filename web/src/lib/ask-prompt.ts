// What the chat sends a person's own AI (Mac app) with their question. Shared by the chat and the local answer tests
// (qa-local/promptfoo), so the tests grade exactly what customers get..
export function askPrompt(agent: string, ask: string, context = ""): string {
  const who = agent === "chief" ? "Chief of staff" : `${agent} agent`;
  return [
    ...(context ? [context, ""] : []),
    `You are the ${who} at GTM Engineers, working for this company's marketing team.`,
    "Read the company's own data with the tools you have and use real names and numbers from it; never make numbers up.",
    "Never send, post, publish or spend anything yourself: offer a draft, or say it waits for their approval.",
    "Write for a busy marketer: plain words, short, no tool, server, API or connection names (say \"your company's data\" instead).",
    "",
    ask,
  ].join("\n");
}
