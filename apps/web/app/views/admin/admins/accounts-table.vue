<script setup lang="ts">
import { MoreHorizontal } from 'lucide-vue-next';
import { RoleName, AdminStatus } from '@repo/core';
import { useAdminFormat } from '~/features/admin';
import type { AdminAccountRow } from '~/features/admin-accounts';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

const props = defineProps<{
  accounts: AdminAccountRow[];
  loading: boolean;
  pending: string | null;
  selfId?: string;
}>();
const emit = defineEmits<{
  changeRole: [account: AdminAccountRow, role: RoleName];
  resetTotp: [account: AdminAccountRow];
  disable: [account: AdminAccountRow];
  enable: [account: AdminAccountRow];
}>();

const { formatDateTime } = useAdminFormat();

const isSelf = (account: AdminAccountRow) => account.id === props.selfId;
const isLocked = (account: AdminAccountRow) =>
  !!account.lockedUntil && new Date(account.lockedUntil) > new Date();
</script>

<template>
  <Card class="py-0">
    <SharedSpinner v-if="loading" pane />
    <Table v-else>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.accounts.columns.email') }}</TableHead>
          <TableHead>{{ $t('admin.accounts.columns.role') }}</TableHead>
          <TableHead>{{ $t('admin.accounts.columns.status') }}</TableHead>
          <TableHead>{{ $t('admin.accounts.columns.totp') }}</TableHead>
          <TableHead>{{ $t('admin.accounts.columns.lastSignIn') }}</TableHead>
          <TableHead class="w-12"
            ><span class="sr-only">{{ $t('admin.accounts.columns.actions') }}</span></TableHead
          >
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow
          v-for="account in accounts"
          :key="account.id"
          :class="{ 'opacity-60': pending === account.id }"
        >
          <TableCell>
            {{ account.email }}
            <span v-if="isSelf(account)" class="text-muted-foreground">({{ $t('admin.accounts.you') }})</span>
          </TableCell>
          <TableCell>
            <span v-if="isSelf(account) || account.status !== AdminStatus.ACTIVE">{{
              $t(`admin.roles.${account.role.toLowerCase()}`)
            }}</span>
            <Select
              v-else
              :model-value="account.role"
              :disabled="pending === account.id"
              @update:model-value="(value) => emit('changeRole', account, value as RoleName)"
            >
              <SelectTrigger class="h-8 w-36" :aria-label="$t('admin.accounts.columns.role')"
                ><SelectValue
              /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="value in Object.values(RoleName)" :key="value" :value="value">
                  {{ $t(`admin.roles.${value.toLowerCase()}`) }}
                </SelectItem>
              </SelectContent>
            </Select>
          </TableCell>
          <TableCell>
            <div class="flex flex-wrap gap-1">
              <Badge variant="soft" :tone="account.status === AdminStatus.ACTIVE ? 'success' : 'muted'">{{
                $t(`admin.accounts.status.${account.status}`)
              }}</Badge>
              <Badge v-if="isLocked(account)" variant="soft" tone="warning">
                {{ $t('admin.accounts.locked') }}
              </Badge>
              <Badge v-if="account.mustChangePassword" variant="secondary">{{
                $t('admin.accounts.mustChangePassword')
              }}</Badge>
            </div>
          </TableCell>
          <TableCell>{{
            account.totpEnabled ? $t('admin.accounts.totpOn') : $t('admin.accounts.totpOff')
          }}</TableCell>
          <TableCell>{{ formatDateTime(account.lastSignInAt) }}</TableCell>
          <TableCell>
            <DropdownMenu v-if="!isSelf(account)">
              <DropdownMenuTrigger as-child>
                <Button
                  variant="ghost"
                  size="icon"
                  :disabled="pending === account.id"
                  :aria-label="$t('admin.accounts.columns.actions')"
                >
                  <MoreHorizontal class="size-4" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem v-if="account.totpEnabled" @select="emit('resetTotp', account)">
                  {{ $t('admin.accounts.resetTotp.button') }}
                </DropdownMenuItem>
                <DropdownMenuItem
                  v-if="account.status === AdminStatus.ACTIVE"
                  class="text-destructive"
                  @select="emit('disable', account)"
                >
                  {{ $t('admin.accounts.disable.button') }}
                </DropdownMenuItem>
                <DropdownMenuItem v-else @select="emit('enable', account)">{{
                  $t('admin.accounts.enable.button')
                }}</DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </Card>
</template>
