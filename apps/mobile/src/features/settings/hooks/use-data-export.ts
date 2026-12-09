import { DataExportStatus } from '@repo/core';
import { Linking } from 'react-native';
import { attempt, ok, readApiError, usePending, type Result } from '@/core/api';
import { downloadDataExport, requestDataExport, useMyDataExport } from '@/core/api/__generated__/users/users';

/** While an export is being prepared the screen refetches this often, so it turns to Download without leaving. */
const EXPORT_POLL_MS = 3000;

/** ACC-140..145: the latest personal data export, a request (one per 24 hours) and the download of a ready file. */
export function useDataExport() {
  const query = useMyDataExport({
    query: {
      staleTime: 0,
      refetchInterval: (q) =>
        q.state.data?.dataExport?.status === DataExportStatus.PENDING ? EXPORT_POLL_MS : false,
    },
  });
  const { pending, track } = usePending();

  const request = (): Promise<Result> =>
    track(async () => {
      const result = await attempt(() => requestDataExport());
      if (!result.ok) return result;
      void query.refetch();
      return ok();
    });

  /** ACC-143: a 5-minute storage URL, opened in the browser. */
  const download = (id: string): Promise<Result> =>
    track(async () => {
      const result = await attempt(() => downloadDataExport(id));
      if (!result.ok) {
        void query.refetch();
        return result;
      }
      await Linking.openURL(result.value.url);
      return ok();
    });

  const data = query.data;
  return {
    latest: data?.dataExport ?? null,
    loading: query.isPending,
    error: data ? null : query.error ? readApiError(query.error) : null,
    pending,
    request,
    download,
    reload: () => query.refetch(),
  };
}
