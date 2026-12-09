import { useState } from 'react';
import { ActivityIndicator, ScrollView } from 'react-native';
import { useTranslation } from 'react-i18next';
import { DataExportStatus } from '@repo/core';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { useDataExport } from '../hooks/use-data-export';
import { errorMessage, type ApiError, type Result } from '@/core/api';
import { LoadError } from '@/shared/components/load-error';
import { formatDateTime } from '@/shared/utils/format-date';
import { COLORS } from '@/shared/theme/colors';

/** ACC-145: "Download my data" with the status of the latest export; ready files open in the browser. */
export function DataExportScreen() {
  const { t } = useTranslation();
  const { latest, loading, error, pending, request, download, reload } = useDataExport();
  const [actionError, setActionError] = useState<ApiError | null>(null);
  const act = async (work: Promise<Result>) => {
    setActionError(null);
    const result = await work;
    if (!result.ok) setActionError(result.error);
  };
  const date = (value?: string | null) => (value ? formatDateTime(value) : '');

  // The hourly sweep may expire a file while the screen is open.
  const expired =
    latest?.status === DataExportStatus.READY &&
    latest.expiresAt != null &&
    new Date(latest.expiresAt) <= new Date();
  const status = expired ? DataExportStatus.EXPIRED : latest?.status;

  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-4 p-5 pb-12"
    >
      <Text>{t('settings.dataExport.hint')}</Text>

      {loading ? <ActivityIndicator /> : null}

      {status === DataExportStatus.PENDING ? (
        <Text>{t('settings.dataExport.pending', { date: date(latest?.requestedAt) })}</Text>
      ) : null}
      {status === DataExportStatus.READY ? (
        <Text>{t('settings.dataExport.ready', { date: date(latest?.expiresAt) })}</Text>
      ) : null}
      {status === DataExportStatus.EXPIRED ? (
        <Text className="text-muted-foreground">{t('settings.dataExport.expired')}</Text>
      ) : null}
      {status === DataExportStatus.FAILED ? (
        <Text className="text-danger">{t('settings.dataExport.failed')}</Text>
      ) : null}
      {actionError ? (
        <Text className="text-sm text-danger">{errorMessage(t, ['settings', 'auth'], actionError)}</Text>
      ) : null}

      {error ? <LoadError error={error} ns={['settings', 'auth']} onRetry={reload} /> : null}

      {!loading && !error && status === DataExportStatus.READY && latest ? (
        <Button disabled={pending} onPress={() => void act(download(latest.id))}>
          {pending ? (
            <ActivityIndicator color={COLORS.white} />
          ) : (
            <Text>{t('settings.dataExport.download')}</Text>
          )}
        </Button>
      ) : null}
      {!loading && !error && status !== DataExportStatus.READY ? (
        <Button
          variant="outline"
          disabled={pending || status === DataExportStatus.PENDING}
          onPress={() => void act(request())}
        >
          {pending ? <ActivityIndicator /> : <Text>{t('settings.dataExport.request')}</Text>}
        </Button>
      ) : null}
    </ScrollView>
  );
}
