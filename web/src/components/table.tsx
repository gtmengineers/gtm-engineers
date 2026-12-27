"use client";
// Shared pieces for data tables: difficulty and score badges, the bar above a table.
import type { ReactNode } from "react";

export const KD = ({ kd }: { kd: number }) => <span className={`kd ${kd < 30 ? "e" : kd < 50 ? "m" : kd < 70 ? "h" : "vh"}`} title={kd < 30 ? "Easy" : kd < 50 ? "Medium" : kd < 70 ? "Hard" : "Very hard"}>{kd}</span>;
export const Score = ({ n }: { n: number }) => <span className={`score ${n >= 70 ? "g" : n >= 50 ? "a" : "r"}`}>{n}</span>;
export function TBar({ children }: { children: ReactNode }) { return <div className="tbar">{children}</div>; }
