// Node's site style reader on fixed pages, for crates/areas/tests/style_vectors.rs.
import { writeFileSync } from "node:fs";
const S = await import(process.cwd() + "/pipeline/site/style.ts");
const fams = ["__Inter_d65c78", "__Inter_Fallback_d65c78", "-apple-system", "'Font Awesome 6 Pro'", "Material Symbols Outlined", "proxima-nova", "'Graphik Web'", "'Playfair Display'", "interDisplay", "GeistSans", "RoobertVF",
  "Bold Sans", "gt_walsheim", "\"Inter var\"", "var(--x)", "Adjusted Arial Fallback", "TT Norms Pro", "Söhne Breit", "Display", "AcmeSans", "Helvetica Neue"];
const google = [["Plus Jakarta Sans"], ["Graphik"], ["Tiempos Headline", "serif"], ["Acme Serif Co", "serif"], ["NotionInter", undefined, "notion"], ["Notion Inter", undefined, "notion"], ["Geist Sans"], ["Inter Display"], ["PP Mori"], ["Inter Var"], ["Berkeley Mono"], ["Weird Code Font"], ["Circular Std"], ["Unknown Face"], ["ff din round", "sans-serif"]];
const pages: [string, string[], string?][] = [
  [`<html><head><style>
  body{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif}
  body{font-family:"Source Sans 3",-apple-system,sans-serif}
  h1,h2{font-family:'Sora',sans-serif;font-weight:700}
  .fa{font-family:"Font Awesome 6 Free"}
</style></head><body><h1>Hi</h1></body></html>`, []],
  [`<style>:root{--font-heading:"Manrope",system-ui;--font-body:var(--base)}:root{--base:'Lato', Arial}</style>`, [`h1{font-family:var(--font-heading)}body{font:16px/1.5 var(--font-body)}`]],
  [`<html class="__variable_abc"><body class="__className_123 antialiased"><h1 class="font-display text-5xl">x</h1></body></html>`, [`.__className_123{font-family:'__Inter_d65c78','__Inter_Fallback_d65c78';font-style:normal}.font-display{font-family:"Sora",sans-serif}`]],
  [`<style>@font-face{font-family:"Circular";src:url(c.woff2)}body{font-family:Circular,Helvetica,Arial,sans-serif}</style>`, []],
  [`<style>body{font-family:-apple-system,"Segoe UI",Helvetica,Arial,sans-serif}</style>`, []],
  [`<style>body{font-family:Roboto,Arial,sans-serif}</style>`, []],
  [`<link rel="preload" as="font" href="/f/InterVariable.woff2?v=4"><p>x</p>`, []],
  [`<link href="https://fonts.googleapis.com/css2?family=Sora:wght@400;700&amp;family=DM+Sans&display=swap" rel="stylesheet"><style>/* c */ .hero-title{font-family:"Tiempos Headline",serif} html[lang=ja] body{font-family:"Noto Sans JP"} @media (min-width:1px){p{font-family:"DM Sans",sans-serif}}</style>`, []],
  [`<body style="font-family: 'Gilroy', sans-serif"><h1 style="font-family:Recoleta">x</h1></body>`, [], "acme"],
  [`<style>.title{font:700 2rem/1.2 'Space Grotesk', sans-serif} body{font-family:var(--missing, "Nunito"), sans-serif}</style>`, []],
];
const B = "https://acme.com/";
const logos = [
  `<header><a href="/"><picture><source media="(prefers-color-scheme: dark)" srcset="/img/logo-white.svg"><img src="/img/logo.svg" alt="Acme"></picture></a></header>`,
  `<nav><img class="block dark:hidden h-8" src="/a/mark.svg" alt="Acme logo"><img class="hidden dark:block h-8" src="/a/mark-2.svg" alt="Acme logo"></nav>`,
  `<header><img src="https://cdn.acme.com/logo-color.png" alt="Acme"><img src="https://cdn.acme.com/logo-white.png" class="sticky-only" alt="Acme"></header>`,
  `<header><img src="/logo.svg" alt="Acme"></header><main><img src="/logos/customer-logo.svg"></main><footer class="footer bg-gray-900"><img src="/logo-footer.svg" alt="Acme"></footer>`,
  `<header><img src="/logo.svg" alt="Acme"></header><footer><img src="/logo.svg" alt="Acme"></footer>`,
  `<div><a href="https://acme.com/"><img src="/brand/acme.svg"></a></div><script>var x='<header><img src="/logo-bad.svg"></header>'</script><p>${"x".repeat(400)}</p>`,
  `<header><a href="/en-us/"><img data-src="/i/wordmark_lt.png" src="data:image/gif;base64,AAAA"></a><img src="/i/logo-dark.png" alt="logo"></header>`,
  `<noscript><header><img src="/n/logo.svg" alt="Acme"></header></noscript>`,
  `<header><img srcset="/s/logo@2x.png 2x, /s/logo.png 1x" alt="Acme logo" id="site-logo"></header><footer class="site-footer"><img src="/s/logo_white.png" alt="logo"></footer>`,
  `<p>no logo here</p>`,
];
const css = [`<link rel="stylesheet" href="/a.css"><link rel="preload" as="style" href="https://cdn.x.com/b.css"><link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter"><link rel="icon" href="/f.ico"><link rel="stylesheet alternate" href="/a.css">`];
const out = {
  families: fams.map((f) => ({ in: f, out: S.cleanFamily(f) })),
  google: google.map(([f, g, b]) => ({ in: [f, g ?? null, b ?? ""], out: S.toGoogle(f!, g, b ?? "") })),
  fonts: pages.map(([h, c, b]) => ({ html: h, css: c, brand: b ?? "", out: S.fontsFromHtml(h, c, b ?? "") })),
  files: ["/f/InterVariable.woff2?v=4", "/f/a1b2c3d4e5f6a7b8.woff2", "/x/Manrope-Bold.woff2", "/x/s.p.woff2", "/x/GT-Walsheim-Regular.woff", "/x/roboto-latin-400.woff2"].map((h) => ({ in: h, out: S.fontFileFamily(h) })),
  googleFams: [`<link href="https://fonts.googleapis.com/css?family=Open+Sans:400,700|Lato">`, `@import url('https://fonts.googleapis.com/css2?family=Space+Grotesk:wght@300..700&family=Inter%20Tight');`].map((t) => ({ in: t, out: S.googleFamilies(t) })),
  logos: logos.map((h) => ({ in: h, out: S.logosFromHtml(h, B) })),
  hrefs: css.map((h) => ({ in: h, out: S.stylesheetHrefs(h, B) })),
};
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
