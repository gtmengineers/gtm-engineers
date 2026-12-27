// The Ad library's tags: one fixed list each, so filters stay short and every ad gets exactly one value. A vision model
// picks them from the picture plus the words (scripts/ad-library-tags.ts); used by the page's filters too.
export const TAGS = {
  stage: ["Awareness", "Consideration", "Conversion"],
  hook: ["Pain point", "Bold claim", "Question", "Big number", "Customer proof", "Analyst / award", "Before / after", "Product demo", "Launch / news", "Humor", "Person speaking", "Offer first"],
  offer: ["None", "Demo", "Free trial", "Product tour", "Report / guide", "Webinar / event", "Template / tool", "Discount", "Case study"],
  look: ["Product UI", "Photo of people", "Illustration", "Text only", "Data / chart", "Talking head", "Motion graphics", "Collage", "Logo / brand"],
  tone: ["Serious", "Bold", "Playful", "Minimal", "Premium", "Technical"],
} as const;
export type TagKey = keyof typeof TAGS;
export const TAG_LABEL: Record<TagKey, string> = { stage: "Funnel stage", hook: "Hook", offer: "Offer", look: "Look", tone: "Tone" };
export const TAG_HINT: Record<TagKey, string> = {
  stage: "Awareness gets the name known · Consideration helps buyers compare · Conversion asks for the sale",
  hook: "What grabs attention first",
  offer: "What the ad asks you to get or do",
  look: "What the picture mostly is",
  tone: "How it feels",
};
export type AdTags = { stage: string; hook: string; offer: string; look: string; tone: string; cta: string | null; onImage: string };
