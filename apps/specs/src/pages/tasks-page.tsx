import { useEffect, useMemo, useState, type DragEvent } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { STATUSES, cards, openBlockers, plans, type Card, type TaskStatus } from '../core/tasks';

const COLUMN: Record<TaskStatus, { label: string; dot: string }> = {
  todo: { label: 'To do', dot: 'bg-slate-400' },
  'in-progress': { label: 'In progress', dot: 'bg-blue-500' },
  review: { label: 'Review', dot: 'bg-violet-500' },
  blocked: { label: 'Blocked', dot: 'bg-red-500' },
  done: { label: 'Done', dot: 'bg-emerald-500' },
  cancelled: { label: 'Cancelled', dot: 'bg-slate-300' },
};

const PRIORITY: Record<string, string> = {
  P0: 'bg-red-100 text-red-700',
  P1: 'bg-orange-100 text-orange-700',
  P2: 'bg-slate-100 text-slate-600',
  P3: 'bg-slate-50 text-slate-400',
};

const MODEL: Record<string, string> = {
  opus: 'bg-purple-50 text-purple-700',
  sonnet: 'bg-sky-50 text-sky-700',
  haiku: 'bg-teal-50 text-teal-700',
};

/**
 * Moving a card is a dev-only convenience: the spec hub has no backend, so the vite dev server
 * runs `pnpm task status` (vite.config.ts `taskBoard`) and HMR brings the changed file back.
 * In a build the board is read-only; the CLI is the way to move tasks.
 */
// `import.meta.hot` exists only under the dev server.
const CAN_MOVE = Boolean(import.meta.hot);

const uniq = (values: string[]) => [...new Set(values.filter(Boolean))].sort();

function Select({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
}) {
  return (
    <select
      aria-label={label}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      className="rounded-md border border-slate-300 bg-white px-2 py-1.5 text-sm text-slate-700 outline-none focus:border-slate-500"
    >
      <option value="">{label}: all</option>
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

function TaskCard({ card, onDragStart }: { card: Card; onDragStart: (e: DragEvent, card: Card) => void }) {
  const blockers = openBlockers(card);
  const draggable = CAN_MOVE && !card.isPlan;
  return (
    <Link
      to={`/specs/${card.slug}`}
      draggable={draggable}
      onDragStart={(e) => onDragStart(e, card)}
      className={`block rounded-md border border-slate-200 bg-white p-3 shadow-sm transition hover:border-slate-300 hover:shadow ${
        draggable ? 'cursor-grab active:cursor-grabbing' : ''
      }`}
    >
      <div className="flex items-center gap-1.5 text-xs">
        <code className="font-semibold text-slate-700">{card.id}</code>
        {card.priority ? (
          <span className={`rounded px-1.5 py-0.5 font-medium ${PRIORITY[card.priority] ?? PRIORITY.P2}`}>
            {card.priority}
          </span>
        ) : null}
        {card.isPlan ? <span className="rounded bg-amber-50 px-1.5 py-0.5 text-amber-700">plan</span> : null}
        {card.owner ? <span className="ml-auto truncate text-slate-400">@{card.owner}</span> : null}
      </div>
      <p className="mt-1.5 text-sm font-medium leading-snug text-slate-900">{card.title}</p>
      {!card.isPlan ? <p className="mt-0.5 truncate text-xs text-slate-400">{card.plan.title}</p> : null}
      <div className="mt-2 flex flex-wrap gap-1 text-[11px]">
        {card.area ? (
          <span className="rounded bg-slate-100 px-1.5 py-0.5 text-slate-600">{card.area}</span>
        ) : null}
        {card.model ? (
          <span className={`rounded px-1.5 py-0.5 ${MODEL[card.model] ?? 'bg-slate-100 text-slate-600'}`}>
            {card.model}
          </span>
        ) : null}
        {card.fixes ? (
          <span className="rounded bg-rose-50 px-1.5 py-0.5 text-rose-700">fix ← {card.fixes}</span>
        ) : null}
        {card.brainstorm ? (
          <span className="rounded bg-yellow-50 px-1.5 py-0.5 text-yellow-700">brainstorm</span>
        ) : null}
        {blockers.length > 0 ? (
          <span className="rounded bg-red-50 px-1.5 py-0.5 text-red-600">⟵ {blockers.join(', ')}</span>
        ) : null}
      </div>
    </Link>
  );
}

export function TasksPage() {
  const [params, setParams] = useSearchParams();
  const [dragOver, setDragOver] = useState<TaskStatus | null>(null);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);

  useEffect(() => {
    document.title = 'Tasks · Spec Hub';
  }, []);

  // Filters live in the URL, like the Doc / Memory switch, so a filtered board is a shareable link.
  const filter = {
    q: params.get('q') ?? '',
    plan: params.get('plan') ?? '',
    area: params.get('area') ?? '',
    owner: params.get('owner') ?? '',
    model: params.get('model') ?? '',
    closed: params.get('closed') === '1',
  };
  const setFilter = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
    setParams(next, { replace: true });
  };

  const visible = useMemo(() => {
    const q = filter.q.trim().toLowerCase();
    return cards.filter((c) => {
      if (!filter.closed && !filter.plan && (c.plan.status === 'done' || c.plan.status === 'cancelled'))
        return false;
      if (filter.plan && c.plan.id !== filter.plan) return false;
      if (filter.area && c.area !== filter.area) return false;
      if (filter.owner && c.owner !== filter.owner) return false;
      if (filter.model && c.model !== filter.model) return false;
      if (q && !`${c.id} ${c.title} ${c.plan.title}`.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [filter.q, filter.plan, filter.area, filter.owner, filter.model, filter.closed]);

  const columns = STATUSES.filter((s) => s !== 'cancelled' || filter.closed);
  const openPlans = plans.filter((p) => filter.closed || (p.status !== 'done' && p.status !== 'cancelled'));

  const onDragStart = (e: DragEvent, card: Card) => {
    e.dataTransfer.setData('text/plain', card.id);
    e.dataTransfer.effectAllowed = 'move';
  };

  const onDrop = async (e: DragEvent, status: TaskStatus) => {
    e.preventDefault();
    setDragOver(null);
    const id = e.dataTransfer.getData('text/plain');
    const card = cards.find((c) => c.id === id);
    if (!card || card.status === status) return;
    setMessage({ text: `Moving ${id} to ${status}…`, error: false });
    try {
      const res = await fetch('/__tasks/status', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ id, status }),
      });
      const text = await res.text();
      // On success the file changes and HMR re-renders the board with the new status.
      setMessage({ text: text.trim() || `${id} → ${status}`, error: !res.ok });
    } catch (err) {
      setMessage({ text: String(err), error: true });
    }
  };

  if (plans.length === 0) {
    return (
      <div className="rounded-lg border border-dashed border-slate-300 bg-white p-10 text-center">
        <p className="font-medium text-slate-700">No tasks yet</p>
        <p className="mt-1 text-sm text-slate-400">
          Create one with <code>pnpm task new "&lt;title&gt;"</code>, or ask an agent to plan it (task-plan
          skill).
        </p>
      </div>
    );
  }

  return (
    <section>
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Tasks</h1>
          <p className="mt-1 text-sm text-slate-500">
            Plans and their phases from <code>specs/tasks/</code>.{' '}
            {CAN_MOVE ? 'Drag a phase to move it (runs pnpm task status).' : 'Move tasks with pnpm task.'}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="search"
            value={filter.q}
            onChange={(e) => setFilter('q', e.target.value)}
            placeholder="Search tasks…"
            className="w-48 rounded-md border border-slate-300 px-3 py-1.5 text-sm outline-none focus:border-slate-500"
          />
          <Select
            label="Plan"
            value={filter.plan}
            options={plans.map((p) => ({ value: p.id, label: `${p.id} ${p.title}` }))}
            onChange={(v) => setFilter('plan', v)}
          />
          <Select
            label="Area"
            value={filter.area}
            options={uniq(cards.map((c) => c.area)).map((v) => ({ value: v, label: v }))}
            onChange={(v) => setFilter('area', v)}
          />
          <Select
            label="Owner"
            value={filter.owner}
            options={uniq(cards.map((c) => c.owner)).map((v) => ({ value: v, label: v }))}
            onChange={(v) => setFilter('owner', v)}
          />
          <Select
            label="Model"
            value={filter.model}
            options={uniq(cards.map((c) => c.model)).map((v) => ({ value: v, label: v }))}
            onChange={(v) => setFilter('model', v)}
          />
          <label className="flex items-center gap-1.5 text-sm text-slate-600">
            <input
              type="checkbox"
              checked={filter.closed}
              onChange={(e) => setFilter('closed', e.target.checked ? '1' : '')}
            />
            Closed plans
          </label>
        </div>
      </div>

      {openPlans.length > 0 ? (
        <div className="mt-6 flex gap-3 overflow-x-auto pb-2">
          {openPlans.map((plan) => {
            const total = plan.phases.length;
            const done = plan.phases.filter((p) => p.status === 'done' || p.status === 'cancelled').length;
            const active = filter.plan === plan.id;
            return (
              <button
                key={plan.id}
                type="button"
                onClick={() => setFilter('plan', active ? '' : plan.id)}
                className={`w-56 shrink-0 rounded-md border p-3 text-left transition ${
                  active
                    ? 'border-slate-900 bg-white shadow'
                    : 'border-slate-200 bg-white hover:border-slate-300'
                }`}
              >
                <div className="flex items-center gap-1.5 text-xs">
                  <code className="font-semibold text-slate-700">{plan.id}</code>
                  <span className={`h-2 w-2 rounded-full ${COLUMN[plan.status].dot}`} />
                  <span className="text-slate-400">{COLUMN[plan.status].label}</span>
                </div>
                <p className="mt-1 truncate text-sm font-medium text-slate-900">{plan.title}</p>
                <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-slate-100">
                  <div
                    className="h-full rounded-full bg-emerald-500"
                    style={{ width: `${total ? (done / total) * 100 : plan.status === 'done' ? 100 : 0}%` }}
                  />
                </div>
                <p className="mt-1 text-xs text-slate-400">
                  {total ? `${done}/${total} phases` : 'no phases'}
                </p>
              </button>
            );
          })}
        </div>
      ) : null}

      {message ? (
        <p
          className={`mt-4 rounded-md px-3 py-2 text-sm ${
            message.error ? 'bg-red-50 text-red-700' : 'bg-slate-100 text-slate-600'
          }`}
        >
          {message.text}
        </p>
      ) : null}

      <div
        className="mt-6 grid gap-4 overflow-x-auto pb-2"
        style={{ gridTemplateColumns: `repeat(${columns.length}, minmax(14rem, 1fr))` }}
      >
        {columns.map((status) => {
          const column = visible.filter((c) => c.status === status);
          return (
            <div
              key={status}
              onDragOver={(e) => {
                if (!CAN_MOVE) return;
                e.preventDefault();
                setDragOver(status);
              }}
              onDragLeave={() => setDragOver((s) => (s === status ? null : s))}
              onDrop={(e) => void onDrop(e, status)}
              className={`flex min-h-48 flex-col rounded-lg p-2 transition ${
                dragOver === status ? 'bg-slate-200' : 'bg-slate-100'
              }`}
            >
              <div className="flex items-center gap-2 px-1 pb-2 text-xs font-semibold uppercase tracking-wide text-slate-500">
                <span className={`h-2 w-2 rounded-full ${COLUMN[status].dot}`} />
                {COLUMN[status].label}
                <span className="ml-auto font-normal text-slate-400">{column.length}</span>
              </div>
              <div className="space-y-2">
                {column.map((card) => (
                  <TaskCard key={card.slug} card={card} onDragStart={onDragStart} />
                ))}
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}
