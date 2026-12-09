<script setup lang="ts">
import { ReportStatus } from '@repo/core';
import { type AdminReportDetail, useQueueAge } from '~/features/admin-queues';
import { computed } from 'vue';
import { useI18n } from '#imports';
import { Card, CardHeader, CardTitle } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Every other report on the target, open ones first; a row opens that report. */
const props = defineProps<{ report: AdminReportDetail; targetName: string; otherOpenCount: number }>();
const emit = defineEmits<{ open: [id: string] }>();

const { t } = useI18n();
const age = useQueueAge();

/** The target's other open reports first; closed ones after. */
const openAgainstTarget = computed(() =>
  (props.report.targetReports ?? []).filter(
    (row) => row.status === ReportStatus.OPEN || row.status === ReportStatus.IN_REVIEW,
  ),
);
const closedAgainstTarget = computed(() =>
  (props.report.targetReports ?? []).filter((row) => !openAgainstTarget.value.includes(row)),
);

const reasonLabels = (reasons: string[]) => reasons.map((reason) => t(`safety.reasons.${reason}`)).join(', ');
</script>

<template>
  <Card class="gap-0 py-0">
    <CardHeader class="py-4">
      <CardTitle class="text-base">
        {{ $t('admin.queues.report.openAgainst', { name: targetName, count: otherOpenCount }) }}
      </CardTitle>
    </CardHeader>
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.queues.report.columns.reasons') }}</TableHead>
          <TableHead>{{ $t('admin.queues.report.columns.status') }}</TableHead>
          <TableHead>{{ $t('admin.queues.report.columns.age') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-if="(report.targetReports ?? []).length === 0">
          <TableCell colspan="3" class="text-center text-muted-foreground">{{
            $t('admin.detail.none')
          }}</TableCell>
        </TableRow>
        <TableRow
          v-for="other in [...openAgainstTarget, ...closedAgainstTarget]"
          :key="other.id"
          class="cursor-pointer"
          :class="{ 'text-muted-foreground': !openAgainstTarget.includes(other) }"
          @click="emit('open', other.id)"
        >
          <TableCell>{{ reasonLabels(other.reasons ?? []) }}</TableCell>
          <TableCell>{{ $t(`admin.queues.reportStatus.${other.status}`) }}</TableCell>
          <TableCell>{{ age(other.createdAt) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </Card>
</template>
