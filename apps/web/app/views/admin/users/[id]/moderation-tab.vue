<script setup lang="ts">
import { useAuditActionLabel } from '~/features/admin-audit';
import { useAdminFormat, AdminJsonDiff } from '~/features/admin';
import type { AdminUserDetail } from '~/features/admin-users';
import { Badge } from '~/shared/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Sanctions and the moderation history of the member (ADM-19). */
defineProps<{ user: AdminUserDetail }>();

const { formatDateTime, formatEnum } = useAdminFormat();
const actionLabel = useAuditActionLabel();
</script>

<template>
  <div class="space-y-4">
    <Card class="gap-0 py-0">
      <CardHeader class="py-4"
        ><CardTitle class="text-base">{{ $t('admin.detail.sanctions') }}</CardTitle></CardHeader
      >
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>{{ $t('admin.detail.sanction.type') }}</TableHead>
            <TableHead>{{ $t('admin.detail.sanction.reason') }}</TableHead>
            <TableHead>{{ $t('admin.detail.sanction.note') }}</TableHead>
            <TableHead>{{ $t('admin.detail.sanction.expires') }}</TableHead>
            <TableHead>{{ $t('admin.detail.sanction.created') }}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-if="user.sanctions.length === 0">
            <TableCell colspan="5" class="text-center text-muted-foreground">{{
              $t('admin.detail.none')
            }}</TableCell>
          </TableRow>
          <TableRow v-for="sanction in user.sanctions" :key="sanction.id">
            <TableCell
              ><Badge variant="outline">{{
                formatEnum('admin.enums.sanctionType', sanction.type)
              }}</Badge></TableCell
            >
            <TableCell>{{ formatEnum('admin.reasons', sanction.reason) }}</TableCell>
            <TableCell class="max-w-md whitespace-pre-line">{{ sanction.note }}</TableCell>
            <TableCell>{{ formatDateTime(sanction.expiresAt) }}</TableCell>
            <TableCell>{{ formatDateTime(sanction.createdAt) }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </Card>

    <Card class="gap-0">
      <CardHeader class="pb-4"
        ><CardTitle class="text-base">{{ $t('admin.detail.history') }}</CardTitle></CardHeader
      >
      <CardContent class="space-y-2">
        <p v-if="user.moderationHistory.length === 0" class="text-sm text-muted-foreground">
          {{ $t('admin.detail.none') }}
        </p>
        <details v-for="event in user.moderationHistory" :key="event.id" class="rounded-md border px-3 py-2">
          <summary class="flex cursor-pointer flex-wrap items-center gap-x-3 gap-y-1 text-sm">
            <Badge variant="secondary">{{ actionLabel(event.action) }}</Badge>
            <span>{{ event.actorEmail ?? event.actorId ?? $t('admin.audit.system') }}</span>
            <span class="ml-auto text-muted-foreground">{{ formatDateTime(event.createdAt) }}</span>
          </summary>
          <div class="pt-3"><AdminJsonDiff :before="event.before" :after="event.after" /></div>
        </details>
      </CardContent>
    </Card>
  </div>
</template>
