<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import { LEDGER_BOOKS, groupDigits, useLedgerMember } from '~/features/admin-ledger';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { onMounted } from 'vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';

/** One member's balances per asset and wallet, and their postings newest first (XAD-31). */
const props = withDefaults(defineProps<{ member?: string }>(), { member: '' });

const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const { filters, balances, entries, loading, busy, searched, invalidMember, failure, pages, search, goTo } =
  useLedgerMember(props.member);

onMounted(() => {
  if (props.member) void search();
});
</script>

<template>
  <div class="space-y-4">
    <form class="flex flex-wrap items-end gap-3" @submit.prevent="search">
      <div class="grid gap-1">
        <Label for="ledger-member" class="text-xs text-muted-foreground">{{
          $t('admin.ledger.memberId')
        }}</Label>
        <Input
          id="ledger-member"
          v-model="filters.memberId"
          class="w-80 font-mono"
          :placeholder="$t('admin.ledger.idPlaceholder')"
          :aria-invalid="invalidMember || undefined"
        />
      </div>
      <div class="grid gap-1">
        <Label class="text-xs text-muted-foreground">{{ $t('admin.ledger.columns.book') }}</Label>
        <Select v-model="filters.book">
          <SelectTrigger class="w-36" :aria-label="$t('admin.ledger.columns.book')"
            ><SelectValue
          /></SelectTrigger>
          <SelectContent>
            <SelectItem v-for="book in LEDGER_BOOKS" :key="book" :value="book">{{
              formatEnum('admin.ledger.enums.book', book)
            }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <Button type="submit" :disabled="loading">{{ $t('admin.ledger.search') }}</Button>
    </form>
    <p v-if="invalidMember" class="text-sm text-destructive">{{ $t('admin.ledger.invalidMember') }}</p>
    <p v-else-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <p v-else-if="!searched" class="text-sm text-muted-foreground">{{ $t('admin.ledger.memberHint') }}</p>

    <template v-if="searched && !failure">
      <h2 class="text-lg font-bold">{{ $t('admin.ledger.balances') }}</h2>
      <SharedSpinner v-if="loading && balances.length === 0" pane />
      <p v-else-if="!loading && balances.length === 0" class="text-sm text-muted-foreground">
        {{ $t('admin.ledger.noBalances') }}
      </p>
      <Table v-else>
        <TableHeader>
          <TableRow>
            <TableHead>{{ $t('admin.ledger.columns.asset') }}</TableHead>
            <TableHead>{{ $t('admin.ledger.columns.wallet') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.ledger.columns.available') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.ledger.columns.locked') }}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="b in balances" :key="`${b.assetId}-${b.walletType}`">
            <TableCell class="font-mono text-xs">{{ b.assetId }}</TableCell>
            <TableCell>{{ formatEnum('admin.ledger.enums.wallet', b.walletType) }}</TableCell>
            <TableCell class="text-right num">{{ groupDigits(b.available) }}</TableCell>
            <TableCell class="text-right num">{{ groupDigits(b.locked) }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>

      <h2 class="text-lg font-bold">{{ $t('admin.ledger.entries') }}</h2>
      <p class="text-xs text-muted-foreground">{{ $t('admin.ledger.minorUnits') }}</p>
      <SharedSpinner v-if="loading && entries.length === 0" pane />
      <p v-else-if="!loading && entries.length === 0" class="text-sm text-muted-foreground">
        {{ $t('admin.ledger.noEntries') }}
      </p>
      <Table v-else :class="busy ? 'opacity-60' : undefined">
        <TableHeader>
          <TableRow>
            <TableHead>{{ $t('admin.ledger.columns.date') }}</TableHead>
            <TableHead>{{ $t('admin.ledger.columns.kind') }}</TableHead>
            <TableHead>{{ $t('admin.ledger.columns.asset') }}</TableHead>
            <TableHead>{{ $t('admin.ledger.columns.wallet') }}</TableHead>
            <TableHead>{{ $t('admin.ledger.columns.side') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.ledger.columns.amount') }}</TableHead>
            <TableHead>{{ $t('admin.ledger.columns.entry') }}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="e in entries" :key="e.id">
            <TableCell class="whitespace-nowrap">{{ formatDateTime(e.createdAt) }}</TableCell>
            <TableCell>{{ formatEnum('admin.ledger.enums.kind', e.kind) }}</TableCell>
            <TableCell class="font-mono text-xs">{{ e.assetId }}</TableCell>
            <TableCell
              >{{ formatEnum('admin.ledger.enums.wallet', e.walletType) }} ·
              {{ formatEnum('admin.ledger.enums.subBalance', e.subBalance) }}</TableCell
            >
            <TableCell>{{ formatEnum('admin.ledger.enums.side', e.side) }}</TableCell>
            <TableCell class="text-right num">{{ groupDigits(e.amount) }}</TableCell>
            <TableCell class="font-mono text-xs text-muted-foreground">{{ e.entryId }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>
      <SharedPaginationControls
        :page="pages.page.value"
        :page-count="pages.pageCount.value"
        :disabled="busy"
        :next-disabled="!pages.hasNext.value || busy"
        @update:page="goTo"
      />
    </template>
  </div>
</template>
