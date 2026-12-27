// Node's ebook PDF writer on fixed inputs, for crates/lp_render/tests/pdf_vectors.rs. Run from .oss-ref (fonts load
// from process.cwd()/pipeline/abm-lp/fonts). No network: the font and image loaders are stubbed.
import { writeFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync, inflateSync } from "node:zlib";
const P = await import(process.cwd() + "/pipeline/abm-lp/pdf.ts");
const F = await import(process.cwd() + "/pipeline/abm-lp/pdf-font.ts");
const I = await import(process.cwd() + "/pipeline/abm-lp/pdf-image.ts");
const T = await import(process.cwd() + "/pipeline/abm-lp/test-fixtures.ts");
const A = await import(process.cwd() + "/pipeline/abm-ads/ads.ts");

const b64 = (b: Uint8Array | Buffer) => Buffer.from(b).toString("base64");
const geist = (w: string) => new Uint8Array(readFileSync(join(process.cwd(), "pipeline/abm-lp/fonts", `Geist-${w}.ttf`)));

// ---- pictures ---------------------------------------------------------------------------------------------------------------
function chunk(t: string, d: Buffer) { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); return Buffer.concat([l, Buffer.from(t, "latin1"), d, Buffer.alloc(4)]); }
/** A PNG of raw rows (each row: filter byte + bytes, already filtered by `filt`). */
function png(w: number, h: number, depth: number, type: number, px: (x: number, y: number) => number[], filt: (y: number) => number, extra: Buffer[] = [], interlace = 0) {
  const chans = ({ 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 } as Record<number, number>)[type]!; const bpp = chans * (depth / 8); const stride = w * bpp;
  const raw: number[][] = [];
  for (let y = 0; y < h; y++) { const r: number[] = []; for (let x = 0; x < w; x++) for (const v of px(x, y)) { if (depth === 16) r.push(v, (v * 7) & 0xff); else r.push(v); } raw.push(r); }
  const rows: Buffer[] = [];
  for (let y = 0; y < h; y++) {
    const f = filt(y); const row = raw[y]!; const up = y ? raw[y - 1]! : null; const out = Buffer.alloc(1 + stride); out[0] = f;
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? row[i - bpp]! : 0, u = up ? up[i]! : 0, c = up && i >= bpp ? up[i - bpp]! : 0; let p = 0;
      if (f === 1) p = a; else if (f === 2) p = u; else if (f === 3) p = (a + u) >> 1; else if (f === 4) { const pp = a + u - c, pa = Math.abs(pp - a), pb = Math.abs(pp - u), pc = Math.abs(pp - c); p = pa <= pb && pa <= pc ? a : pb <= pc ? u : c; }
      out[1 + i] = (row[i]! - p) & 0xff;
    }
    rows.push(out);
  }
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = depth; ihdr[9] = type; ihdr[12] = interlace;
  const z = deflateSync(Buffer.concat(rows));
  // Split the data over two IDAT chunks.
  const half = Math.floor(z.length / 2);
  return new Uint8Array(Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", ihdr), ...extra, chunk("IDAT", z.subarray(0, half)), chunk("IDAT", z.subarray(half)), chunk("IEND", Buffer.alloc(0))]));
}
function jpeg(w: number, h: number, comps: number) {
  const app0 = Buffer.from([0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0]);
  const sof = Buffer.from([0xff, 0xc0, 0x00, 0x11, 8, h >> 8, h & 0xff, w >> 8, w & 0xff, comps, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]);
  return new Uint8Array(Buffer.concat([Buffer.from([0xff, 0xd8]), app0, Buffer.from([0xff, 0xc4, 0x00, 0x04, 0, 0]), sof, Buffer.from([0xff, 0xd9])]));
}
const pal = Buffer.from([255, 0, 0, 0, 255, 0, 0, 0, 255, 10, 20, 30]);
const images: Record<string, Uint8Array> = {
  testPng: I.testPng(),
  testPng40: I.testPng(40, 12),
  rgbFilters: png(5, 5, 8, 2, (x, y) => [x * 40, y * 50, (x * y * 13) & 255], (y) => y % 5),
  rgba16: png(3, 4, 16, 6, (x, y) => [x * 80, y * 60, 200, y === 2 ? 100 : 255], (y) => (y * 3) % 5),
  gray: png(4, 3, 8, 0, (x, y) => [x * 60 + y], (y) => 4 - (y % 5)),
  gray16: png(4, 3, 16, 0, (x, y) => [x * 60 + y], () => 2),
  grayAlpha: png(4, 2, 8, 4, (x, y) => [x * 60, y ? 128 : 255], () => 3),
  palette: png(4, 2, 8, 3, (x) => [x], () => 1, [chunk("PLTE", pal), chunk("tRNS", Buffer.from([255, 128]))]),
  paletteOpaque: png(4, 2, 8, 3, (x, y) => [(x + y) & 3], () => 0, [chunk("PLTE", pal)]),
  interlaced: png(2, 2, 8, 2, () => [1, 2, 3], () => 0, [], 1),
  palette16: png(2, 2, 16, 3, () => [0], () => 0, [chunk("PLTE", pal)]),
  jpegRgb: jpeg(300, 100, 3),
  jpegGray: jpeg(20, 10, 1),
  jpegCmyk: jpeg(20, 10, 4),
  garbage: new Uint8Array(Buffer.from("GIF89a-not-a-supported-picture")),
  short: new Uint8Array([0x89, 0x50, 0x4e, 0x47]),
  brokenZlib: (() => { const b = Buffer.from(I.testPng()); b[b.length - 20] ^= 0xff; b[b.length - 25] ^= 0x55; return new Uint8Array(b); })(),
};
const imgOut = (img: any) => img && { w: img.w, h: img.h, dict: img.dict, data: b64(img.dict.includes("FlateDecode") ? inflateSync(img.data) : img.data), smask: img.smask ? { dict: img.smask.dict, data: b64(inflateSync(img.smask.data)) } : null };
const pictures = Object.entries(images).map(([name, bytes]) => { let out: any = null; try { out = imgOut(I.pdfImage(bytes)); } catch (e) { out = { error: String(e) }; } return { name, in: b64(bytes), out }; });

// ---- fonts ------------------------------------------------------------------------------------------------------------------
const codes = [32, 65, 66, 97, 0xe9, 0x95, 0x93, 0x94, 0x80, 0x85, 0x81, 0xff, 0x2d, 0x31];
const fonts = ["Regular", "SemiBold", "Bold"].map((w) => {
  const t = F.parseTtf(geist(w), `Geist-${w}`)!;
  return { file: `Geist-${w}.ttf`, name: t.name, unitsPerEm: t.unitsPerEm, bbox: t.bbox, ascent: t.ascent, descent: t.descent, capHeight: t.capHeight, italicAngle: t.italicAngle, weight: t.weight,
    numGlyphs: t.numGlyphs, widths: t.widths, glyphs: Array.from({ length: 256 }, (_, c) => t.glyphOf(c)), subset: b64(t.subset(codes)), subsetCodes: codes };
});
const notFont = F.parseTtf(new Uint8Array(Buffer.from("OTTO-a-cff-font-here-and-more-bytes")), "X");
const winAnsi = ["Plain ASCII", "Café “quoted” — dash – ‘s’ …", "→ ← ₹ ✓ × ≈ −", "a\u00a0b\u2009c\u202fd", "tab\there\nline\r\x01", "€ Š Ÿ ™ • ‰", "日本語 😀 Ωmega", "\u0081\u008d"].map((s) => ({ in: s, out: F.toWinAnsi(s) }));

// ---- PDFs ---------------------------------------------------------------------------------------------------------------------
const year = new Date().getFullYear();
const lib = T.testProof(); const book = T.testEbook();
const editions = ["base", ...book.editions.map((e: any) => e.id)];
const blocks = editions.map((ed) => ({ ed, out: P.pdfBlocks(book, ed, lib) }));

const loaders = {
  none: { font: async () => null, image: async () => null },
  logo: { font: async () => null, image: async () => images.testPng40 },
  brand: { font: async (fam: string, w: number) => (fam === "Brandy Sans" && w === 700 ? geist("Bold") : fam === "Body Face" && w === 500 ? geist("SemiBold") : fam === "Body Face" && w === 400 ? geist("Regular") : null),
    image: async (url: string) => (url.includes("dark") ? images.jpegRgb : images.testPng) },
};
const forCases: any[] = [
  { name: "mfg with logo", ed: "ed_mfg", brand: { ...T.TEST_BRAND, logoUrl: "https://fernway.example/logo.png" }, loader: "logo" },
  { name: "base plain", ed: "base", brand: T.TEST_BRAND, loader: "none" },
  { name: "null edition, no brand name", ed: null, brand: { name: "", colors: ["#ffffff", "#eeeeee"], fonts: { head: "x", body: "" } }, loader: "none" },
  { name: "brand fonts and dark logo", ed: book.editions[book.editions.length - 1]!.id, brand: { name: "Acme (Labs)", colors: ["#E04A3B"], fonts: { head: "Brandy Sans", body: "Body Face" }, logoUrl: "https://a.example/l.png", logoDarkUrl: "https://a.example/dark.jpg" }, loader: "brand" },
  { name: "unknown edition", ed: "ed_nope", brand: { name: "Fernway", colors: ["not a color", "#12AB9c"], fonts: { head: "Inter", body: "Inter" }, logoUrl: "https://a.example/garbage" }, loader: "none" },
];
for (const c of forCases) {
  P.usePdfLoaders((loaders as any)[c.loader]);
  c.year = year; c.out = b64(await P.ebookPdfFor(book, c.ed, c.brand, lib));
}
const long = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. ";
const docs: any[] = [
  { name: "every block", doc: { title: "The finance close playbook: a very long title that goes on and on 😀 past seventy units", subtitle: "Subtitle with “quotes”, ₹ prices and → arrows\nand a second line", edition: "Manufacturing edition",
    brand: "Fern(way) \\ Co", meta: "2026 · 14 pages", accent: "#12AB9C", year: 2030, blocks: [
      { t: "h", text: "Introduction" }, { t: "p", text: long.repeat(6) + "\n\nNext paragraph ✓ with ≈ odd − chars and a verylongwordthatcannotbewrappedanywhereatallbecauseithasnospacesinsideitwhatsoever." },
      { t: "gap" }, { t: "h", text: "Chapter heading that is long enough to wrap onto a second line of the page here", kicker: "Chapter 1" },
      { t: "ul", items: ["One", long, "", "Three € items"] }, { t: "ul", items: Array.from({ length: 24 }, (_, i) => `Check item ${i + 1} ${i % 3 ? "" : long}`), check: true },
      { t: "panel", on: true }, { t: "h", text: "Acme cut close time by 40%", kicker: "Customer story · Acme" }, { t: "p", text: long.repeat(10) },
      { t: "stats", stats: [{ value: "40%", label: "faster close" }, { value: "$1,234,567,890", label: "saved over the first year of use, a long label that wraps lines" }, { value: "3x", label: "" }, { value: "9", label: "x" }, { value: "dropped", label: "fifth" }] },
      { t: "quote", text: "It changed how we close (really).", who: "Jane Doe · CFO, Acme" }, { t: "quote", text: long, who: "" }, { t: "panel", on: false },
      { t: "panel", on: false }, { t: "stats", stats: [] }, { t: "stats", stats: [{ value: "1", label: "one" }] },
    ] } },
  { name: "empty", doc: { title: "", edition: "", brand: "", accent: "bad", year: 2026, blocks: [] } },
  { name: "panel across pages", doc: { title: "Short", edition: "Base", brand: "B", accent: "#000000", year: 2027, blocks: [{ t: "panel", on: true }, ...Array.from({ length: 12 }, () => ({ t: "p", text: long.repeat(3) })), { t: "panel", on: false }, { t: "p", text: "after" }] } },
  { name: "logo on dark", doc: { title: "T", edition: "E", brand: "Brand", accent: "#3B45E0", year: 2026, blocks: [{ t: "h", text: "x" }], logo: I.pdfImage(images.jpegRgb), logoOnDark: true }, logo: "jpegRgb" },
  { name: "logo chip", doc: { title: "T", edition: "E", brand: "Brand", accent: "#3b45e0", year: 2026, blocks: [], logo: I.pdfImage(images.rgba16) }, logo: "rgba16" },
];
for (const d of docs) d.out = b64(P.ebookPdf(d.doc));
const docsOut = docs.map((d) => ({ name: d.name, logo: d.logo ?? null, doc: { ...d.doc, logo: undefined }, out: d.out }));

// ---- the 1:1 ad's line fitting --------------------------------------------------------------------------------------------
const fitTexts = ["Close your books in 3 days, not 10", "", "  leading and trailing  ", "A".repeat(120), "Supercalifragilisticexpialidocious word that is long and keeps going on and on and on for a while here", "Acme Corp: finance teams 😀 love “this”", "one two\tthree\nfour"];
const fit: any[] = [];
for (const t of fitTexts) for (const [w, s, m, mi] of [[552, 56, 3, 18], [1032, 88, 4, 18], [552, 26, 2, 18], [100, 40, 1, 30], [60, 20, 1, 18]]) fit.push({ t, w, s, m, mi, out: A.fit(t, w, s, m, mi) });

writeFileSync(process.argv[2], JSON.stringify({ fit, images: pictures, fonts, notFont: notFont === null, winAnsi, ebook: book, lib, blocks, forCases, docs: docsOut }, null, 1));
