// The demo Mac's AI apps (Fernway): what Settings › Your AI shows on the demo.
import type { MacAi } from "@/components/agent-frame/ai-models";

export const DEMO_AIS: MacAi[] = [
  { id: "claude", name: "Claude Code", kind: "cli", installed: true, signedIn: true, line: "On your Claude plan", models: [{ id: "opus", name: "Claude Opus", tier: "deep" }, { id: "fable", name: "Claude Fable", tier: "deep" }, { id: "sonnet", name: "Claude Sonnet", tier: "everyday" }, { id: "haiku", name: "Claude Haiku", tier: "quick" }] },
  { id: "codex", name: "Codex", kind: "cli", installed: true, signedIn: true, line: "On your ChatGPT plan", models: [{ id: "gpt-6.2-sol", name: "GPT-6.2-Sol", tier: "everyday" }, { id: "gpt-6.2-astra", name: "GPT-6.2-Astra", tier: "deep" }, { id: "gpt-6-luna", name: "GPT-6-Luna", tier: "quick" }] },
  { id: "gemini", name: "Antigravity CLI", kind: "cli", installed: false, signedIn: false, line: "Not installed", models: [] },
  { id: "opencode", name: "OpenCode", kind: "cli", installed: false, signedIn: false, line: "Not installed", models: [] },
  { id: "openrouter", name: "OpenRouter", kind: "key", installed: false, signedIn: false, line: "Paste a key to use it", models: [] },
];
