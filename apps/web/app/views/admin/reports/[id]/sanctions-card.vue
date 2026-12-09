<script setup lang="ts">
import { useAdminFormat } from '~/features/admin';
import type { AdminReportDetail } from '~/features/admin-queues';
import { Badge } from '~/shared/ui/badge';
import { Card, CardHeader, CardTitle } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Sanctions already taken against the target (MOD-14). */
defineProps<{ report: AdminReportDetail }>();

const { formatDateTime, formatEnum } = useAdminFormat();
</script>

<template>
  <Card class="gap-0 py-0 lg:col-span-2">
    <CardHeader class="py-4"
      ><CardTitle class="text-base">{{ $t('admin.detail.sanctions') }}</CardTitle></CardHeader
    >
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.detail.sanction.type') }}</TableHead>
          <TableHead>{{ $t('admin.detail.sanction.reason') }}</TableHead>
          <TableHead>{{ $t('admin.detail.sanction.note') }}</TableHead>
          <TableHead>{{ $t('admin.detail.sanction.created') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-if="(report.targetActions ?? []).length === 0">
          <TableCell colspan="4" class="text-center text-muted-foreground">{{
            $t('admin.detail.none')
          }}</TableCell>
        </TableRow>
        <TableRow v-for="sanction in report.targetActions" :key="sanction.id">
          <TableCell
            ><Badge variant="outline">{{
              formatEnum('admin.enums.sanctionType', sanction.type)
            }}</Badge></TableCell
          >
          <TableCell>{{ formatEnum('admin.reasons', sanction.reason) }}</TableCell>
          <TableCell class="max-w-md whitespace-pre-line">{{ sanction.note }}</TableCell>
          <TableCell>{{ formatDateTime(sanction.createdAt) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </Card>
</template>
