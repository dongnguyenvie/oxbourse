<script setup lang="ts">
import { DataExportStatus } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useDataExport } from '../composables/use-data-export';
import { computed, onMounted } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';

/** ACC-145: "Download my data" with the status of the latest export. */
const settingsError = useErrorMessage('settings');
const state = useDataExport();
const { dateTime: when } = useFormat();

onMounted(state.refresh);

// The sweep may expire a file while the page is open.
const status = computed(() => {
  const row = state.latest.value;
  if (!row) return null;
  if (row.status === DataExportStatus.READY && row.expiresAt && new Date(row.expiresAt) <= new Date())
    return DataExportStatus.EXPIRED;
  return row.status;
});
const canRequest = computed(() => status.value !== DataExportStatus.PENDING);
const errorMessage = computed(() => settingsError(state.failure.value));
</script>

<template>
  <div class="flex flex-col gap-4">
    <p class="text-sm text-muted-foreground">{{ $t('settings.dataExport.hint') }}</p>

    <SharedLoadError v-if="state.loadFailure.value" @retry="state.refresh" />
    <Skeleton v-else-if="!state.loaded.value" class="h-16 w-full" />

    <template v-else>
      <p v-if="status === DataExportStatus.PENDING" class="text-sm" role="status">
        {{ $t('settings.dataExport.pending', { date: when(state.latest.value?.requestedAt) }) }}
      </p>
      <p v-else-if="status === DataExportStatus.READY" class="text-sm" role="status">
        {{ $t('settings.dataExport.ready', { date: when(state.latest.value?.expiresAt) }) }}
      </p>
      <p v-else-if="status === DataExportStatus.EXPIRED" class="text-sm text-muted-foreground" role="status">
        {{ $t('settings.dataExport.expired') }}
      </p>
      <p v-else-if="status === DataExportStatus.FAILED" class="text-sm text-destructive" role="alert">
        {{ $t('settings.dataExport.failed') }}
      </p>

      <SharedFormError :message="errorMessage" />

      <div class="flex flex-wrap gap-2">
        <Button
          v-if="status === DataExportStatus.READY"
          class="rounded-full"
          :disabled="state.downloading.value"
          @click="state.downloadFile"
        >
          {{ $t('settings.dataExport.download') }}
        </Button>
        <Button
          v-if="status !== DataExportStatus.READY"
          variant="outline"
          class="rounded-full"
          :disabled="!canRequest || state.requesting.value"
          @click="state.requestExport"
        >
          {{ $t('settings.dataExport.request') }}
        </Button>
      </div>
    </template>
  </div>
</template>
