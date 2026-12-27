// The infographic looks: everything is made by AI. A look is a visual style: its finish, type, colors and texture,
// shown by an example picture (public/infographics/looks/<id>.webp). The structure (steps, a list, a comparison, an
// iceberg…) comes from the content: the customer's AI picks it. Any look works as one image or a carousel.
// When making, the brand's colors replace the example's. A brand can also save its own looks, which come first.
export type LookKind = "single" | "carousel";
export type Look = {
  id: string; name: string;
  /** when to pick it */ suits: string;
  /** how it's drawn: background, type, illustration, decoration, texture. What the image model copies. */ finish: string;
  /** only for making the example picture once: its structure, its own colors and its words */
  example: { layout: string; palette: string; title: string; lines: string[] };
};

export const LOOKS: Look[] = [
  { id: "minimal", name: "Minimalist", suits: "Clean, calm, lets the words speak",
    finish: "Swiss minimalism: a plain white or off-white background, huge amounts of empty space, a strict grid, thin precise sans-serif type with a very large light headline, hairline rules, small numbers, one single accent color used sparingly. No illustration, no shadows, no texture.",
    example: { layout: "A numbered list of 5 items down the page, each a short bold line with a thin rule between them.", palette: "white, black, mid gray, one accent of signal red", title: "Five rules for shorter meetings", lines: ["01 Start with the decision needed", "02 Invite only who decides", "03 Twenty-five minutes, not thirty", "04 Notes written during, not after", "05 End with one owner per task"] } },
  { id: "handwritten", name: "Handwritten", suits: "Personal, like notes from a mentor",
    finish: "Handwritten notebook: lined or dotted paper texture, everything in a natural marker and pen handwriting, hand-drawn boxes, arrows, underlines, circles and small doodles, a highlighter swipe on key words, slightly imperfect lines. It should feel like a page from someone's real notebook.",
    example: { layout: "A mind map: the main idea circled in the center, 5 branches drawn out to short notes, arrows and doodles around them.", palette: "warm cream paper, dark blue ink, black marker, a yellow highlighter", title: "What I wish I knew in year one", lines: ["Center: Year one in sales", "Ask more, pitch less", "Your CRM is your memory", "Follow up twice", "Learn the product cold", "Find a mentor early"] } },
  { id: "pop", name: "Bold pop", suits: "Loud, scroll-stopping, big claims",
    finish: "Neo-brutalist pop: thick black outlines on everything, flat bright color blocks, chunky heavy sans-serif type, hard offset black shadows, simple bold icons, stickers and starbursts. Loud and confident.",
    example: { layout: "A 2×2 grid of big-number cards, each one huge number with a short line under it.", palette: "hot pink, electric yellow, cobalt blue, black, white", title: "Cold email in numbers", lines: ["3%: average reply rate", "47%: of replies come after follow-up 2", "8 words: best subject length", "Tuesday: highest open rate"] } },
  { id: "editorial", name: "Editorial", suits: "Thoughtful, premium, an opinion piece",
    finish: "Magazine editorial: elegant high-contrast serif headline, refined serif body, generous margins, thin column rules, small caps labels, a drop cap or pull quote, subtle paper texture, fine line illustrations at most. Like a page from a quality business magazine.",
    example: { layout: "A two-column comparison table: row labels on the left, one column per option, 4 rows.", palette: "ivory paper, ink black, deep burgundy accent", title: "Spreadsheet vs CRM", lines: ["Columns: Spreadsheet, CRM", "Follow-ups: Manual | Automatic", "History: Scattered | One timeline", "Reporting: Copy-paste | Live dashboard", "Sharing: One person | Whole team"] } },
  { id: "watercolour", name: "Watercolor", suits: "Warm, illustrated, a story or a metaphor",
    finish: "Soft watercolor illustration: painted washes with visible paper grain, gentle bleeding edges, a central illustrated metaphor, rounded friendly sans-serif labels on soft pill chips, handwritten side notes with arrows.",
    example: { layout: "An iceberg: the small tip above the water with what people see, a large body below split into 2 layers with what does the work.", palette: "sea teal, soft aqua, sand, warm coral accent, white", title: "The iceberg of a great onboarding", lines: ["Above: Welcome email, Login works", "Process: Kickoff call, Setup checklist, First win in week 1", "Foundations: Clean data, Clear owner, Success plan", "Notes: What customers see / What keeps them"] } },
  { id: "neon", name: "Dark neon", suits: "Tech, AI, data, a modern edge",
    finish: "Dark mode tech: a near-black background with a subtle grid or noise, glowing neon gradients, frosted-glass cards with thin luminous borders, modern geometric sans-serif, small line icons that glow. Futuristic but readable.",
    example: { layout: "A cheat sheet: 6 small cards in 2 columns, each with an icon, a bold tip and one line.", palette: "near-black, electric violet, cyan, hot magenta glow, white text", title: "Prompting cheat sheet", lines: ["Give it a role", "Show one example", "Say the format", "Ask for steps first", "Set the length", "Ask it to check itself"] } },
  { id: "clay", name: "3D clay", suits: "Friendly, playful, product ideas",
    finish: "Soft 3D clay render: rounded matte clay shapes and objects with soft shadows and gentle lighting, pastel colors, chunky rounded sans-serif, everything looks touchable and toy-like.",
    example: { layout: "A pyramid of 4 stacked clay layers, widest at the bottom, each with a name and one line.", palette: "pastel lilac, mint, peach, butter yellow, soft white", title: "The content pyramid", lines: ["Top: Big launches, 2 a year", "Pillar posts: 1 a month", "Weekly posts: Lessons, wins", "Base: Daily comments and replies"] } },
  { id: "riso", name: "Risograph print", suits: "Indie, creative, stands out in the feed",
    finish: "Risograph print: grainy textured inks, two or three spot colors that overprint and slightly misregister, halftone dot shading, bold condensed display type, rough poster energy.",
    example: { layout: "Myth vs fact: 4 rows of paired cards, the myth crossed out on the left, the fact bold on the right.", palette: "fluorescent pink, teal blue, warm off-white paper, overprints where they meet", title: "Myths about outbound", lines: ["Myth: Cold email is dead | Fact: Bad cold email is dead", "Myth: More volume wins | Fact: Better lists win", "Myth: Buyers hate calls | Fact: Buyers hate bad calls", "Myth: AI writes it all | Fact: AI drafts, you decide"] } },
  { id: "collage", name: "Paper collage", suits: "Crafty, human, a journey or plan",
    finish: "Cut-paper collage: torn and cut colored paper shapes, visible paper fibres, strips of tape, paper clips, stickers, typewriter and cut-out letter labels, layered with soft drop shadows like a scrapbook.",
    example: { layout: "A step path: 5 numbered stops along a winding paper road from bottom to top, each with a short title.", palette: "kraft brown, mustard, forest green, brick orange, cream", title: "Your first 30 days as an SDR", lines: ["1 Learn the product", "2 Call 10 customers", "3 Build your list", "4 Write your sequence", "5 Book meetings"] } },
  { id: "blueprint", name: "Blueprint", suits: "Systems, frameworks, how things fit",
    finish: "Technical blueprint: a deep blue background with a fine white grid, white line drawings, dimension lines and callouts, monospace and technical sans-serif labels, engineering-drawing feel.",
    example: { layout: "A layer stack: 5 isometric slabs drawn as a technical diagram, each labeled with a callout line.", palette: "deep blueprint blue, white lines, pale cyan highlights", title: "A simple sales tech stack", lines: ["Top: LinkedIn and email", "Sequences: Follow-ups on autopilot", "CRM: One record per account", "Data: Contacts and signals", "Base: Your ICP and messaging"] } },
];

export const lookOf = (id?: string) => LOOKS.find((l) => l.id === id);

// ---- an AI-made infographic (shared by the page and the engine) --------------------------------------------------------
export type PlanSlide = { role: "single" | "cover" | "point" | "closing"; texts: string[]; arrangement: string; /** a point slide's layout (pipeline/infographics/design.ts) */ layout?: string };
/** The words of an infographic, written by the customer's AI: every text that appears, and where each one goes. */
export type Plan = { title: string; slides: PlanSlide[] };
export type Source = { kind: "post" | "text" | "idea"; text: string; postId?: string };
export type Check = { ok: boolean; note: string };
export type SlideChecks = { state: string; attempts: number; text?: Check; colour?: Check; look?: Check; error?: string; by?: string };
/** One made picture (or carousel): kept so the person can go back to it. */
export type IgVersion = { keys: string[]; pdfKey?: string; at: string; note: string; lookId: string; kind: LookKind; plan: Plan; checks: SlideChecks[] };
/** A job in progress for an infographic. */
export type IgMaking = { job?: string; action: "make" | "edit" | "look"; state: "starting" | "writing" | "making" | "ready" | "failed"; step?: string; error?: string; instruction?: string; slides?: SlideChecks[]; /** seconds so far */ seconds?: number };
/** A look the brand saved: from one of its infographics, or made new from a description or an example picture. */
export type BrandLook = { id: string; name: string; layout: string; finish: string; kind: LookKind; exampleKey: string; t: number };
export const brandLookId = (id: string) => `brand:${id}`;
