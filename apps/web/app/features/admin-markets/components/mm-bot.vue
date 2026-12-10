<script setup lang="ts">
import { Pause, Play } from 'lucide-vue-next';
import { onMounted, ref } from 'vue';
import { useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import { AdminConfirmDialog, useAdminErrorMessage } from '~/features/admin';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { useMmBot } from '../composables/use-mm-bot';

/** The market-maker bot with its kill switch (XAD-22, PAP-11): stopping asks first. */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { bot, loading, busy, loadFailure, actionFailure, refresh, setKilled } = useMmBot();

onMounted(refresh);

const confirmingStop = ref(false);

async function stop() {
  const done = await setKilled(true);
  confirmingStop.value = false;
  if (done) pushAlert(t('admin.markets.mmBot.stop.done'), { status: 'success' });
}

async function start() {
  if (await setKilled(false)) pushAlert(t('admin.markets.mmBot.start.done'), { status: 'success' });
}
</script>

<template>
  <Card class="gap-3 p-4">
    <div class="flex flex-wrap items-center gap-3">
      <h2 class="text-base font-semibold">{{ $t('admin.markets.mmBot.title') }}</h2>
      <template v-if="bot">
        <Badge variant="soft" :tone="bot.running ? 'success' : bot.killed ? 'warning' : 'muted'">{{
          bot.running
            ? $t('admin.markets.mmBot.running')
            : bot.killed
              ? $t('admin.markets.mmBot.stopped')
              : $t('admin.markets.mmBot.disabled')
        }}</Badge>
        <Button v-if="bot.killed" class="ml-auto" size="sm" variant="outline" :disabled="busy" @click="start"
          ><Play class="size-4" /> {{ $t('admin.markets.mmBot.start.button') }}</Button
        >
        <Button
          v-else
          class="ml-auto"
          size="sm"
          variant="destructive"
          :disabled="busy"
          @click="confirmingStop = true"
          ><Pause class="size-4" /> {{ $t('admin.markets.mmBot.stop.button') }}</Button
        >
      </template>
    </div>

    <SharedSpinner v-if="loading" />
    <p v-if="loadFailure" class="text-sm text-destructive" role="alert">{{ errorMessage(loadFailure) }}</p>
    <p v-if="actionFailure" class="text-sm text-destructive" role="alert">
      {{ errorMessage(actionFailure) }}
    </p>

    <template v-if="bot">
      <p v-if="!bot.enabled" class="text-sm text-muted-foreground">
        {{ $t('admin.markets.mmBot.disabledNote') }}
      </p>
      <dl class="grid gap-x-6 gap-y-1 text-sm sm:grid-cols-[auto_1fr]">
        <dt class="text-muted-foreground">{{ $t('admin.markets.mmBot.member') }}</dt>
        <dd class="font-mono text-xs">{{ bot.memberId ?? '—' }}</dd>
        <dt class="text-muted-foreground">{{ $t('admin.markets.mmBot.symbols') }}</dt>
        <dd class="font-mono">{{ bot.symbols.join(', ') || '—' }}</dd>
        <dt class="text-muted-foreground">{{ $t('admin.markets.mmBot.inventory') }}</dt>
        <dd class="font-mono tabular-nums">
          <span v-if="!bot.inventory.length" class="font-sans text-muted-foreground">{{
            $t('admin.markets.mmBot.noInventory')
          }}</span>
          <span v-for="row in bot.inventory" :key="row.symbol" class="mr-4"
            >{{ row.symbol }} {{ row.netBase }}</span
          >
        </dd>
      </dl>
    </template>

    <AdminConfirmDialog
      v-model:open="confirmingStop"
      :title="$t('admin.markets.mmBot.stop.title')"
      :body="$t('admin.markets.mmBot.stop.body')"
      :confirm-label="$t('admin.markets.mmBot.stop.confirm')"
      destructive
      :busy="busy"
      @confirm="stop"
    />
  </Card>
</template>
