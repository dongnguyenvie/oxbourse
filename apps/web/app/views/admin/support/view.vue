<script setup lang="ts">
import { LifeBuoy } from 'lucide-vue-next';
import { SupportCategory, SupportRequestStatus } from '@repo/core';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import {
  useSupportRequests,
  type SupportRequestRow,
  AdminSupportRequestSheet,
} from '~/features/admin-support';
import { computed, onMounted, ref, watch } from 'vue';
import { useHead, useI18n } from '#imports';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Badge } from '~/shared/ui/badge';
import { Card } from '~/shared/ui/card';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import { parseEnum } from '~/shared/utils/parse-enum';

/** Support inbox (APP-19, APP-20, ADM-32, `support:read`): safety first, then longest waiting; status and category filters. */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();
const { filters, rows, total, loading, busy, closing, failure, pages, search, goTo, close } =
  useSupportRequests();

useHead({ title: () => t('admin.support.title') });

const ALL = 'all';
const status = computed({
  get: () => filters.status ?? ALL,
  set: (value: string) => (filters.status = parseEnum(value, SupportRequestStatus)),
});
const category = computed({
  get: () => filters.category ?? ALL,
  set: (value: string) => (filters.category = parseEnum(value, SupportCategory)),
});

watch(
  () => [filters.status, filters.category],
  () => void search(),
);
onMounted(search);

const selectedId = ref<string | null>(null);
const selected = computed(() => rows.value.find((row) => row.id === selectedId.value) ?? null);
const sheetOpen = computed({
  get: () => selected.value !== null,
  set: (value: boolean) => {
    if (!value) selectedId.value = null;
  },
});

const preview = (row: SupportRequestRow) =>
  row.message.length > 120 ? `${row.message.slice(0, 120)}…` : row.message;
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.support.title') }}</h1>

    <div class="flex flex-wrap items-center gap-3">
      <Select v-model="status">
        <SelectTrigger class="w-40" :aria-label="$t('admin.support.columns.status')"
          ><SelectValue
        /></SelectTrigger>
        <SelectContent>
          <SelectItem :value="ALL">{{ $t('admin.support.allStatuses') }}</SelectItem>
          <SelectItem v-for="value in Object.values(SupportRequestStatus)" :key="value" :value="value">
            {{ $t(`admin.support.status.${value}`) }}
          </SelectItem>
        </SelectContent>
      </Select>
      <Select v-model="category">
        <SelectTrigger class="w-44" :aria-label="$t('admin.support.columns.category')"
          ><SelectValue
        /></SelectTrigger>
        <SelectContent>
          <SelectItem :value="ALL">{{ $t('admin.support.allCategories') }}</SelectItem>
          <SelectItem v-for="value in Object.values(SupportCategory)" :key="value" :value="value">
            {{ $t(`admin.support.category.${value}`) }}
          </SelectItem>
        </SelectContent>
      </Select>
    </div>

    <Alert v-if="failure && !sheetOpen" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <Card class="py-0">
      <SharedSpinner v-if="loading" pane />
      <div v-else-if="!rows.length" class="flex flex-col items-center gap-2 py-16 text-muted-foreground">
        <LifeBuoy class="size-8" />
        {{ $t('admin.support.empty') }}
      </div>
      <Table v-else :class="{ 'opacity-60': busy }">
        <TableHeader>
          <TableRow>
            <TableHead>{{ $t('admin.support.columns.category') }}</TableHead>
            <TableHead>{{ $t('admin.support.columns.message') }}</TableHead>
            <TableHead>{{ $t('admin.support.columns.email') }}</TableHead>
            <TableHead>{{ $t('admin.support.columns.status') }}</TableHead>
            <TableHead>{{ $t('admin.support.columns.created') }}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <!-- WEB-73: a row that opens on click is reachable by Tab and opened by Enter or Space -->
          <TableRow
            v-for="row in rows"
            :key="row.id"
            class="cursor-pointer focus-visible:bg-muted focus-visible:outline-none"
            tabindex="0"
            @click="selectedId = row.id"
            @keydown.enter.prevent="selectedId = row.id"
            @keydown.space.prevent="selectedId = row.id"
          >
            <TableCell>
              <Badge variant="soft" :tone="row.category === SupportCategory.SAFETY ? 'danger' : 'muted'">{{
                $t(`admin.support.category.${row.category}`)
              }}</Badge>
            </TableCell>
            <TableCell class="max-w-md truncate">{{ preview(row) }}</TableCell>
            <TableCell class="max-w-48 truncate">
              {{ row.email ?? row.accountEmail ?? (row.userId ? $t('admin.support.member') : '—') }}
            </TableCell>
            <TableCell>
              <Badge variant="soft" :tone="row.status === SupportRequestStatus.OPEN ? 'accent' : 'success'">{{
                $t(`admin.support.status.${row.status}`)
              }}</Badge>
            </TableCell>
            <TableCell class="whitespace-nowrap">{{ formatDateTime(row.createdAt) }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>
      <div v-if="!loading && rows.length" class="border-t border-border p-3">
        <SharedPaginationControls
          :page="pages.page.value"
          :page-count="pages.pageCount.value"
          :total="total"
          :total-label="$t('admin.support.total', { count: total })"
          :disabled="busy"
          :next-disabled="!pages.hasNext.value || busy"
          @update:page="goTo"
        />
      </div>
    </Card>

    <AdminSupportRequestSheet
      v-model:open="sheetOpen"
      :request="selected"
      :closing="closing"
      :error="errorMessage(failure)"
      :close="close"
    />
  </section>
</template>
