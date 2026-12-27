// A pricing mock: prices as they show today vs the softer way. Not a product screen:
// it 404s in production builds.
import { notFound } from "next/navigation";
import { PricingMock } from "./mock";

export default function Page() {
  if (process.env.NODE_ENV === "production") notFound();
  return <PricingMock />;
}
