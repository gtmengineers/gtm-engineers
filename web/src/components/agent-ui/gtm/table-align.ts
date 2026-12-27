import { isValidElement, type ReactNode } from "react";

/**
 * Numeric columns sit right-aligned (header and cells). BoardUI's `.bui-table th`
 * rule is unlayered CSS, so a `text-end` utility on a column never wins; the
 * shared GTM table wrappers add `NUM_CLASS` instead, styled in app/gtm/gtm.css.
 */
export const NUM_CLASS = "gtm-num";

const NUMERIC = /^[~≈<>]?\s*[-+−]?\s*\$?\s*\d[\d,]*(\.\d+)?\s*(%|k|K|M|x|×|pts?|s|ms|\/mo|\/wk|\/day)?$/;
const EMPTY = /^(|—|–|-|n\/a)$/i;

function text(node: ReactNode, depth = 0): string | null {
  if (node === null || node === undefined || typeof node === "boolean") return "";
  if (typeof node === "number") return String(node);
  if (typeof node === "string") return node;
  if (Array.isArray(node)) {
    const parts = node.map((n) => text(n, depth));
    return parts.some((p) => p === null) ? null : parts.join("");
  }
  if (isValidElement<{ children?: ReactNode }>(node) && depth < 3) {
    const children = node.props.children;
    if (children === undefined) return null; // can't see what it renders
    return text(children, depth + 1);
  }
  return null;
}

/** "yes" = looks like a number, "empty" = blank or a dash, "no" = anything else, "unknown" = can't tell. */
export function cellKind(node: ReactNode): "yes" | "no" | "empty" | "unknown" {
  const t = text(node);
  if (t === null) return "unknown";
  const s = t.trim();
  if (EMPTY.test(s)) return "empty";
  return NUMERIC.test(s) ? "yes" : "no";
}

/** A column is numeric when at least one cell is a number and none is text. */
export function isNumericColumn(cells: ReactNode[]): boolean {
  let yes = 0;
  for (const c of cells) {
    const k = cellKind(c);
    if (k === "no") return false;
    if (k === "yes") yes++;
  }
  return yes > 0;
}
