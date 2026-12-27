import type { Angle } from "@/lib/report";
import { readable } from "@/components/outbound-agent";
import type { Cell } from "./types";

export const EXAMPLE = "Find SaaS companies with 50 to 500 people in the US, and get me their Head of Operations to email.";
export const WIDTH: Record<string, number> = { company: 210, domain: 180, employees: 130, country: 130 };
export const KIND_WIDTH: Record<string, number> = { judge: 180, enrichment: 220, waterfall: 240, ai: 330, formula: 160, input: 160, research: 300, branch: 130 };
// Columns you fill by hand: their type's icon in the header and the + Add column menu.
export const TYPE_ICON: Record<string, string> = { text: "type", number: "hash", date: "calendar", url: "link", image: "image", richtext: "file", file: "folder", checkbox: "check", select: "list", multiselect: "layers" };
export const WATERFALLS: [string, string][] = [["work_email", "Work email"], ["personal_email", "Personal email"], ["phone", "Mobile phone"], ["linkedin", "LinkedIn profile"], ["domain", "Domain"], ["company", "Company details"]];
// Order: Text, Number, Date, URL, Image URL, Rich text, File | Checkbox, Single select, Multi-select.
export const MANUAL: [string, string][] = [["text", "Text"], ["number", "Number"], ["date", "Date"], ["url", "URL"], ["image", "Image URL"], ["richtext", "Rich text"], ["file", "File"], ["checkbox", "Checkbox"], ["select", "Single select"], ["multiselect", "Multi-select"]];

export const condition = readable;
export const NOT_FOUND: Record<string, string> = { phone: "No phone number found", email: "No email found", work_email: "No email found", personal_email: "No email found", linkedin: "No LinkedIn profile found", domain: "No domain found", company: "No company found" };
/** The angle cell beside a research report: written, waiting for the customer's Claude, or not yet. */
export const angleOf = (c?: Cell): Angle | null => (!c ? null : c.status === "done" ? { text: String(c.data?.text ?? c.display), at: "" } : c.status === "on_hold" ? { waiting: true, at: "" } : null);

export const ago = (iso?: string | null) => { if (!iso) return ""; const s = (Date.now() - new Date(iso).getTime()) / 1000; if (s < 60) return "less than a minute ago"; if (s < 3600) return `${Math.round(s / 60)} min ago`; if (s < 86400) return `${Math.round(s / 3600)} h ago`; return `${Math.round(s / 86400)} days ago`; };
export const plural = (n: number, one: string, many = one + "s") => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

export const STEPS = ["Describe who", "Approve the plan", "Table fills", "Enrich, then keep or send to a play"];
export const TOP_MENU = "__top";
