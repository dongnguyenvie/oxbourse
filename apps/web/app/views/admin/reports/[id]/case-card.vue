<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { useAdminFormat } from '~/features/admin';
import type { AdminReportDetail } from '~/features/admin-queues';
import { useI18n } from '#imports';
import { NuxtLink } from '#components';
import { Card, CardContent, CardHeader, CardTitle } from '~/shared/ui/card';

/** The case: target, reporter, reasons, context, dates and details (MOD-14). */
defineProps<{ report: AdminReportDetail; targetName: string }>();

const { t } = useI18n();
const { formatDateTime } = useAdminFormat();

const reasonLabels = (reasons: string[]) => reasons.map((reason) => t(`safety.reasons.${reason}`)).join(', ');
</script>

<template>
  <Card>
    <CardHeader
      ><CardTitle class="text-base">{{ $t('admin.queues.report.case') }}</CardTitle></CardHeader
    >
    <CardContent>
      <dl class="grid grid-cols-[9rem_1fr] gap-x-4 gap-y-2 text-sm">
        <dt class="text-muted-foreground">{{ $t('admin.queues.report.reported') }}</dt>
        <dd>
          <NuxtLink
            :to="ROUTES.admin.userDetail(report.reportedId)"
            class="underline-offset-2 hover:underline"
            >{{ targetName }}</NuxtLink
          >
          <span class="text-muted-foreground"> · {{ $t(`admin.memberStatus.${report.targetStatus}`) }}</span>
        </dd>
        <dt class="text-muted-foreground">{{ $t('admin.queues.report.reporter') }}</dt>
        <dd>
          <NuxtLink
            :to="ROUTES.admin.userDetail(report.reporterId)"
            class="underline-offset-2 hover:underline"
          >
            {{ report.reporterFirstName ?? $t('admin.detail.noName') }}
          </NuxtLink>
        </dd>
        <dt class="text-muted-foreground">{{ $t('admin.queues.report.columns.reasons') }}</dt>
        <dd>{{ reasonLabels(report.reasons ?? []) }}</dd>
        <dt class="text-muted-foreground">{{ $t('admin.queues.report.context') }}</dt>
        <dd>{{ $t(`admin.queues.reportContext.${report.context}`) }}</dd>
        <dt class="text-muted-foreground">{{ $t('admin.queues.report.filed') }}</dt>
        <dd>{{ formatDateTime(report.createdAt) }}</dd>
        <template v-if="report.resolvedAt">
          <dt class="text-muted-foreground">{{ $t('admin.queues.report.resolved') }}</dt>
          <dd>{{ formatDateTime(report.resolvedAt) }}</dd>
        </template>
        <dt class="text-muted-foreground">{{ $t('admin.queues.report.details') }}</dt>
        <dd class="whitespace-pre-line">{{ report.details || '—' }}</dd>
      </dl>
    </CardContent>
  </Card>
</template>
