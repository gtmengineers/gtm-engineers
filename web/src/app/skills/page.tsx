// Skills moved into Settings › Your AI (19 Nov); old links land there (the new app's, not the old Settings).
import { redirect } from "next/navigation";
export default function SkillsMoved() { return redirect("/agent?settings=ai"); }
