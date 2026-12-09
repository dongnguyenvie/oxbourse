import type { AdminAuditLogParams, AuditEntry } from '~/core/api/__generated__/admin/models';
import { adminAuditLog } from '~/core/api/__generated__/admin/admin-audit/admin-audit';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { reactive, ref } from 'vue';

export type AuditLogRow = AuditEntry;

const PAGE_SIZE = 50;

export interface AuditLogFilters {
  actorId: string;
  targetUserId: string;
  action: string | null;
  /** `YYYY-MM-DD` from the date inputs, read as whole local days. */
  from: string;
  to: string;
}

function startOfDay(date: string): string | null {
  return date ? new Date(`${date}T00:00:00`).toISOString() : null;
}

function endOfDay(date: string): string | null {
  return date ? new Date(`${date}T23:59:59.999`).toISOString() : null;
}

/** Audit log (admin.md Audit log): newest first, 50 per page. */
export function useAuditLog(initial: Partial<AuditLogFilters> = {}) {
  const filters = reactive<AuditLogFilters>({
    actorId: '',
    targetUserId: '',
    action: null,
    from: '',
    to: '',
    ...initial,
  });
  const rows = ref<AuditLogRow[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const params: AdminAuditLogParams = {
      first: PAGE_SIZE,
      after: pages.after.value ?? undefined,
      actorId: filters.actorId.trim() || undefined,
      targetUserId: filters.targetUserId.trim() || undefined,
      action: filters.action ?? undefined,
      from: startOfDay(filters.from) ?? undefined,
      to: endOfDay(filters.to) ?? undefined,
    };
    const result = await adminCall(() => adminAuditLog(params));
    busy.value = false;
    loading.value = false;
    failure.value = result.failure;
    if (result.failure) {
      rows.value = [];
      return;
    }
    rows.value = result.data.data ?? [];
    pages.received(result.data.pageInfo);
  }

  function search() {
    pages.reset();
    return load();
  }

  function goTo(page: number) {
    pages.page.value = page;
    return load();
  }

  return { filters, rows, loading, busy, failure, pages, search, goTo };
}
