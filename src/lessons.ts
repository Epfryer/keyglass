// Lessons: short "how do I…" paths, task first, keys second. Each lesson is a few steps, and each
// step names one command that KeyGlass already explains (packs/explain/<app>.json), so a lesson is
// only as good as - and never goes beyond - the checked explanations behind it.
// Files: packs/lessons/<app>.json (written by tools/lesson_author.py).
import type { Binding } from "./keys";
import { explainId, type ExplainData } from "./plain";

export interface LessonStep {
  /** Explanation id of the command used in this step ("line", "fillet", "free transform"). */
  command: string;
  /** What to do, in plain words, in the context of this task. */
  say: string;
}

export interface Lesson {
  id: string;
  /** "Draw a simple floor plan" */
  title: string;
  /** One sentence: what you'll have at the end. */
  goal: string;
  level: "first steps" | "next steps";
  steps: LessonStep[];
  status?: "ai-checked" | "ai-unreviewed" | "reviewed";
}

export interface LessonFile {
  schema: number;
  app: string;
  lessons: Lesson[];
}

/** A step ready to show: the binding that performs it (if KeyGlass knows one) and the explanation title. */
export interface ShownStep {
  step: LessonStep;
  binding: Binding | null;
  title: string;
}

/** Problems with a lesson file (empty = valid). Steps must point at explained commands. */
export function validateLessons(file: LessonFile, data: ExplainData | null): string[] {
  const out: string[] = [];
  const ids = new Set<string>();
  for (const l of file.lessons ?? []) {
    if (!l.id || ids.has(l.id)) out.push(`lesson id missing or repeated: ${l.id}`);
    ids.add(l.id);
    if (!l.title?.trim() || !l.goal?.trim()) out.push(`${l.id}: needs a title and a goal`);
    if (!l.steps?.length || l.steps.length > 8) out.push(`${l.id}: needs 1-8 steps`);
    for (const s of l.steps ?? []) {
      if (!s.say?.trim()) out.push(`${l.id}: a step has no text`);
      if (data && !data.entries[s.command]) out.push(`${l.id}: "${s.command}" is not an explained command`);
    }
  }
  return out;
}

/** Steps with the matching binding (shortcut first, then typed alias) for this app. */
export function showSteps(lesson: Lesson, bindings: Binding[], data: ExplainData | null): ShownStep[] {
  const byId = new Map<string, Binding>();
  for (const b of bindings) {
    const id = explainId(b.command);
    const prev = byId.get(id);
    if (!prev || (prev.kind === "alias" && b.kind === "shortcut")) byId.set(id, b);
  }
  return lesson.steps.map((step) => ({
    step,
    binding: byId.get(step.command) ?? null,
    title: data?.entries[step.command]?.title ?? step.command,
  }));
}

/** Should Enter on this search open a lesson rather than pick a shortcut? Only for a clear task
 *  ("room outline", "cut out a person"): 2+ real words, all in the lesson's title. */
export function lessonForEnter(lessons: Lesson[], query: string): Lesson | null {
  const words = query.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length > 2 && !["how", "the", "and", "want", "make"].includes(w));
  if (words.length < 2) return null;
  return lessons.find((l) => words.every((w) => l.title.toLowerCase().includes(w.replace(/s$/, "")))) ?? null;
}

/** Lessons that match a search ("cut someone out", "floor plan"): every word in title or goal. */
export function matchLessons(lessons: Lesson[], query: string): Lesson[] {
  const words = query.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length > 2 && !["how", "the", "and", "want", "make"].includes(w));
  if (!words.length) return [];
  return lessons.filter((l) => {
    const hay = `${l.title} ${l.goal}`.toLowerCase();
    return words.every((w) => hay.includes(w) || hay.includes(w.replace(/s$/, "")));
  });
}

// Every packs/lessons/<app>.json is bundled; only lessons that passed the check are shown.
const files = import.meta.glob<LessonFile>("../packs/lessons/*.json", { eager: true, import: "default" });
const byApp = new Map(Object.values(files).map((f) => [f.app, f]));

/** Checked lessons for an app key ("autocad"), first steps first. */
export function lessonsFor(app: string | null | undefined): Lesson[] {
  const f = app ? byApp.get(app) : undefined;
  const order = { "first steps": 0, "next steps": 1 } as const;
  return (f?.lessons ?? []).filter((l) => l.status === "ai-checked" || l.status === "reviewed")
    .map((l, i) => ({ l, i })).sort((a, b) => order[a.l.level] - order[b.l.level] || a.i - b.i).map(({ l }) => l);
}
