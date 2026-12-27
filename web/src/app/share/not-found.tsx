import { AuthShell } from "@/components/agent-ui/kit/auth";

/** A share link that doesn't exist or was stopped: the same card as sign-in. */
export default function ShareNotFound() {
  return <AuthShell title="Link not found" line="It was stopped or never existed. Ask whoever shared it for a new one." />;
}
