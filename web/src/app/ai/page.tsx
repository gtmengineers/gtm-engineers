"use client";
// AI Visibility opens on its Overview tab; each tab has its own address (/ai/overview, /ai/sources, …).
import { useRouter } from "next/navigation";
import { useEffect } from "react";

export default function AiIndex() { const router = useRouter(); useEffect(() => { router.replace("/ai/overview"); }, [router]); return null; }
