// Types only, from pipeline/search/plan-import (the server code stays on the Rust server). Made by scripts/extract-types.mjs.

export type ImportType = "blog" | "comparison" | "feature" | "case_study" | "white_paper" | "pillar" | "social" | "newsletter" | "team";

export type ImportRow = {
  type: ImportType; keyword: string; keywordGuessed: boolean; title: string; url: string; date: string;
  outline: string[]; notes: string; source: string;
  /** The plan's own word for the type when it isn't one of ours ("Guide" → Blog post), shown beside the pick. */
  label?: string;
};
