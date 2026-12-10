<script setup lang="ts">
import { Plus } from 'lucide-vue-next';
import { useAdminErrorMessage, AdminConfirmDialog } from '~/features/admin';
import {
  useAdminMarkets,
  AdminMarketsCreateDialog,
  AdminMarketsMmBot,
  type AdminMarketRow,
} from '~/features/admin-markets';
import MarketsTable from './markets-table.vue';
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Button } from '~/shared/ui/button';

/**
 * Spot markets (XAD-21, SPT-9, `exchange:markets_write`): the symbols with their filters, create,
 * halt (new orders refused, cancels kept) and resume (the book is as it was); and the
 * market-maker bot with its kill switch (XAD-22).
 */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { markets, assets, loading, failure, pending, refresh, halt, resume, create } = useAdminMarkets();

useHead({ title: () => t('admin.markets.title') });
onMounted(refresh);

const createOpen = ref(false);

const halting = ref<AdminMarketRow | null>(null);
const haltOpen = computed({
  get: () => halting.value !== null,
  set: (value: boolean) => {
    if (!value) halting.value = null;
  },
});

async function runHalt() {
  if (!halting.value) return;
  const { symbol } = halting.value;
  const failed = await halt(symbol);
  halting.value = null;
  if (!failed) pushAlert(t('admin.markets.halt.done', { symbol }), { status: 'success' });
}

async function runResume(market: AdminMarketRow) {
  if (!(await resume(market.symbol)))
    pushAlert(t('admin.markets.resume.done', { symbol: market.symbol }), { status: 'success' });
}

function created(market: AdminMarketRow) {
  pushAlert(t('admin.markets.create.done', { symbol: market.symbol }), { status: 'success' });
}
</script>

<template>
  <section class="w-full space-y-4">
    <div class="flex items-center justify-between gap-4">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.markets.title') }}</h1>
      <Button @click="createOpen = true"
        ><Plus class="size-4" /> {{ $t('admin.markets.create.button') }}</Button
      >
    </div>

    <Alert v-if="failure" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <MarketsTable
      :markets="markets"
      :assets="assets"
      :loading="loading"
      :pending="pending"
      @halt="(market) => (halting = market)"
      @resume="runResume"
    />

    <AdminMarketsMmBot />

    <AdminMarketsCreateDialog
      v-model:open="createOpen"
      :assets="assets"
      :create="create"
      @created="created"
    />

    <AdminConfirmDialog
      v-model:open="haltOpen"
      :title="$t('admin.markets.halt.title', { symbol: halting?.symbol ?? '' })"
      :body="$t('admin.markets.halt.body')"
      :confirm-label="$t('admin.markets.halt.confirm')"
      destructive
      :busy="pending !== null"
      @confirm="runHalt"
    />
  </section>
</template>
