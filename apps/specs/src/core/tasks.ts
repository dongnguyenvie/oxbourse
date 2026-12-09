import { corpus } from './corpus';
import type { SpecSource } from './spec-types';

/**
 * The task board, derived from the corpus: a spec whose frontmatter says `kind: plan` or
 * `kind: phase` is a task (packages/repo-skills writes them with `pnpm task`). Same rules as
 * packages/repo-skills/scripts/lib/tasks.mjs — status lives in each phase, a plan's is derived.
 */
export const STATUSES = ['todo', 'in-progress', 'review', 'blocked', 'done', 'cancelled'] as const;
export type TaskStatus = (typeof STATUSES)[number];

const CLOSED: ReadonlySet<TaskStatus> = new Set(['done', 'cancelled']);

export interface Phase {
  slug: string;
  id: string;
  title: string;
  planId: string;
  status: TaskStatus;
  area: string;
  model: string;
  brainstorm: boolean;
  priority: string;
  owner: string;
  branch: string;
  blockedBy: string[];
  /** On a fix phase: the test phase that found the bug (`pnpm task fix`). */
  fixes: string;
  updated: string;
  order: number;
}

export interface Plan {
  slug: string;
  id: string;
  title: string;
  status: TaskStatus;
  priority: string;
  owner: string;
  created: string;
  phases: Phase[];
}

const str = (v: unknown): string => (typeof v === 'string' ? v : typeof v === 'number' ? String(v) : '');
const strList = (v: unknown): string[] => (Array.isArray(v) ? v.map(str).filter(Boolean) : []);
const status = (v: unknown): TaskStatus =>
  (STATUSES as readonly string[]).includes(str(v)) ? (str(v) as TaskStatus) : 'todo';
/** `RB-12.1 API schema` → `API schema`; the id is shown on its own. */
const withoutId = (title: string, id: string): string =>
  id && title.startsWith(`${id} `) ? title.slice(id.length + 1) : title;
const folderOf = (slug: string): string => slug.slice(0, slug.lastIndexOf('/'));

function toPhase(spec: SpecSource): Phase {
  const d = spec.frontmatter;
  const id = str(d.id);
  return {
    slug: spec.slug,
    id,
    title: withoutId(spec.title, id),
    planId: str(d.plan),
    status: status(d.status),
    area: str(d.area),
    model: str(d.model),
    // js-yaml reads `yes` as a string (YAML 1.2); accept a real boolean too.
    brainstorm: d.brainstorm === true || d.brainstorm === 'yes',
    priority: str(d.priority),
    owner: str(d.owner),
    branch: str(d.branch),
    blockedBy: strList(d.blocked_by),
    fixes: str(d.fixes),
    updated: str(d.updated),
    order: typeof d.order === 'number' ? d.order : 0,
  };
}

export function planStatus(plan: Plan, own: TaskStatus): TaskStatus {
  const s = plan.phases.map((p) => p.status);
  if (s.length === 0) return own;
  if (s.every((x) => CLOSED.has(x))) return s.includes('done') ? 'done' : 'cancelled';
  if (s.some((x) => x === 'in-progress' || x === 'review')) return 'in-progress';
  if (s.includes('done')) return s.includes('blocked') ? 'blocked' : 'in-progress';
  if (s.includes('blocked')) return 'blocked';
  return 'todo';
}

function buildPlans(): Plan[] {
  const plans = new Map<string, Plan & { own: TaskStatus }>();
  const phases: Phase[] = [];
  for (const spec of corpus) {
    const kind = spec.frontmatter.kind;
    if (kind === 'plan') {
      const d = spec.frontmatter;
      const id = str(d.id);
      plans.set(folderOf(spec.slug), {
        slug: spec.slug,
        id,
        title: withoutId(spec.title, id),
        status: 'todo',
        own: status(d.status),
        priority: str(d.priority),
        owner: str(d.owner),
        created: str(d.created),
        phases: [],
      });
    } else if (kind === 'phase') {
      phases.push(toPhase(spec));
    }
  }
  for (const phase of phases) plans.get(folderOf(phase.slug))?.phases.push(phase);
  return [...plans.values()]
    .map(({ own, ...plan }) => {
      plan.phases.sort((a, b) => a.order - b.order);
      return { ...plan, status: planStatus(plan, own) };
    })
    .sort(
      (a, b) => b.created.localeCompare(a.created) || b.id.localeCompare(a.id, undefined, { numeric: true }),
    );
}

/** Every plan, newest first, with its phases in order. */
export const plans: Plan[] = buildPlans();

/** A plan without phases is a card on the board itself. */
export interface Card {
  slug: string;
  id: string;
  title: string;
  plan: Plan;
  status: TaskStatus;
  area: string;
  model: string;
  brainstorm: boolean;
  priority: string;
  owner: string;
  blockedBy: string[];
  fixes: string;
  /** A plan card cannot be dragged: `pnpm task status` moves phases only when a plan has them. */
  isPlan: boolean;
}

export const cards: Card[] = plans.flatMap((plan): Card[] =>
  plan.phases.length > 0
    ? plan.phases.map((p) => ({ ...p, plan, isPlan: false }))
    : [
        {
          slug: plan.slug,
          id: plan.id,
          title: plan.title,
          plan,
          status: plan.status,
          area: '',
          model: '',
          brainstorm: false,
          priority: plan.priority,
          owner: plan.owner,
          blockedBy: [],
          fixes: '',
          isPlan: true,
        },
      ],
);

const statusById = new Map(cards.map((c) => [c.id, c.status]));

/** Blockers of a card that are not closed yet. */
export function openBlockers(card: Card): string[] {
  return card.blockedBy.filter((id) => {
    const s = statusById.get(id) ?? (plans.find((p) => p.id === id)?.status as TaskStatus | undefined);
    return !s || !CLOSED.has(s);
  });
}

export function isTask(spec: SpecSource): boolean {
  return spec.frontmatter.kind === 'plan' || spec.frontmatter.kind === 'phase';
}
