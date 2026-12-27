// The operator view is for our own team, not a client: no client shell, no client setup.
import { OperatorView } from "@/components/outbound-operator";

export default function Operator() {
  return <main style={{ padding: "48px 24px", background: "var(--n25)", minHeight: "100vh" }}><div style={{ maxWidth: 1080, margin: "0 auto" }}><OperatorView /></div></main>;
}
