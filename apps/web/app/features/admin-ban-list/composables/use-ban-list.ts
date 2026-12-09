import type { BanEntry } from '~/core/api/__generated__/admin/models';
import {
  adminAddBanEntry,
  adminBanEntries,
  adminRemoveBanEntry,
} from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import type { BanEntryForm } from '../ban-entry-form';
import { ref } from 'vue';

export type BanEntryRow = BanEntry;

const PAGE_SIZE = 50;

/** Ban list (moderation.md MOD-21..23): newest first, 50 per page; add by raw value, remove with a note. */
export function useBanList() {
  const rows = ref<BanEntryRow[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const saving = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminBanEntries({ first: PAGE_SIZE, after: pages.after.value ?? undefined }),
    );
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

  function refresh() {
    pages.reset();
    return load();
  }

  function goTo(page: number) {
    pages.page.value = page;
    return load();
  }

  /** Resolves to the failure (also held in `failure` for the dialog), `null` once added (ENG-302). */
  async function add(form: BanEntryForm): Promise<ApiFailure | null> {
    saving.value = true;
    const result = await adminCall(() =>
      adminAddBanEntry({
        kind: form.kind,
        value: form.value.trim(),
        reason: form.reason,
        note: form.note.trim(),
      }),
    );
    saving.value = false;
    failure.value = result.failure;
    if (result.failure) return result.failure;
    // A value already listed returns its original row (MOD-22): back to page 1 shows it in place.
    await refresh();
    return null;
  }

  async function remove(row: BanEntryRow, note: string): Promise<ApiFailure | null> {
    saving.value = true;
    const result = await adminCall(() => adminRemoveBanEntry(row.id, { note: note.trim() }));
    saving.value = false;
    failure.value = result.failure;
    if (result.failure) return result.failure;
    await load();
    return null;
  }

  return { rows, loading, busy, saving, failure, pages, refresh, goTo, add, remove };
}
