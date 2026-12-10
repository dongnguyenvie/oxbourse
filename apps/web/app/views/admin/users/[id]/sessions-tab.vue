<script setup lang="ts">
import { useAdminFormat } from '~/features/admin';
import type { AdminUserDetail } from '~/features/admin-users';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Signed-in devices of the member (admin.md Screens). */
defineProps<{ user: AdminUserDetail }>();

const { formatDateTime, formatEnum } = useAdminFormat();
</script>

<template>
  <Card class="py-0">
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.detail.session.device') }}</TableHead>
          <TableHead>{{ $t('admin.detail.session.platform') }}</TableHead>
          <TableHead>{{ $t('admin.detail.session.ip') }}</TableHead>
          <TableHead>{{ $t('admin.detail.session.lastUsed') }}</TableHead>
          <TableHead>{{ $t('admin.detail.session.created') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-if="user.sessions.length === 0">
          <TableCell colspan="5" class="text-center text-muted-foreground">{{
            $t('admin.detail.none')
          }}</TableCell>
        </TableRow>
        <TableRow v-for="session in user.sessions" :key="session.id">
          <TableCell>{{ session.deviceName ?? '—' }}</TableCell>
          <TableCell
            >{{ formatEnum('admin.metrics.platforms', session.platform)
            }}<span v-if="session.appVersion" class="text-muted-foreground">
              · {{ session.appVersion }}</span
            ></TableCell
          >
          <TableCell class="font-mono text-xs">{{ session.ip ?? '—' }}</TableCell>
          <TableCell>{{ formatDateTime(session.lastUsedAt) }}</TableCell>
          <TableCell>{{ formatDateTime(session.createdAt) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </Card>
</template>
