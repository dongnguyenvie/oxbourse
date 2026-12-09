import {
  downloadDataExport,
  myDataExport,
  requestDataExport,
} from '~/core/api/__generated__/member/users/users';
import type { DataExport } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

/**
 * Settings → Download my data (ACC-140..145): the latest export with its status, a request (one per
 * 24 hours) and the download of a ready file.
 */
export function useDataExport() {
  const latest = ref<DataExport | null>(null);
  const loaded = ref(false);
  const loadFailure = ref<ApiFailure | null>(null);
  const failure = ref<ApiFailure | null>(null);
  const requesting = ref(false);
  const downloading = ref(false);

  async function refresh(): Promise<ApiFailure | null> {
    loadFailure.value = null;
    try {
      latest.value = (await myDataExport()).dataExport;
      loaded.value = true;
      return null;
    } catch (e) {
      loadFailure.value = errorFailure(e);
      return loadFailure.value;
    }
  }

  async function requestExport(): Promise<ApiFailure | null> {
    failure.value = null;
    requesting.value = true;
    try {
      latest.value = (await requestDataExport()).dataExport;
      return null;
    } catch (e) {
      failure.value = errorFailure(e);
      return failure.value;
    } finally {
      requesting.value = false;
    }
  }

  /** ACC-143: fetches a 5-minute storage URL and navigates to it. */
  async function downloadFile(): Promise<ApiFailure | null> {
    if (!latest.value) return null;
    failure.value = null;
    downloading.value = true;
    try {
      const { url } = await downloadDataExport(latest.value.id);
      window.location.assign(url);
      return null;
    } catch (e) {
      failure.value = errorFailure(e);
      // Expired meanwhile: show the new state.
      await refresh();
      return failure.value;
    } finally {
      downloading.value = false;
    }
  }

  return {
    latest,
    loaded,
    loadFailure,
    failure,
    requesting,
    downloading,
    refresh,
    requestExport,
    downloadFile,
  };
}
