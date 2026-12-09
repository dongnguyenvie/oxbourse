<script setup lang="ts">
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import SharedFormError from '~/shared/components/form-error.vue';
import { Card } from '~/shared/ui/card';
import { Tabs, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import type { FuturesModesState } from '../composables/use-futures-modes';
import type { PerpMarginType } from '../futures-trade-types';

/**
 * XUI-22: the margin type of the screen's symbol (isolated or cross, RSK-51) and the member's
 * position mode (one-way or hedge, RSK-53). A change with a position or an open order is refused by
 * the API and its message shows under the controls; nothing is changed on screen until it answers.
 */
const props = defineProps<{ modes: FuturesModesState }>();
const emit = defineEmits<{ changed: [] }>();

const modesError = useErrorMessage('futuresTrade.modes');

async function onMargin(value: unknown) {
  const next = value as PerpMarginType;
  if (next === props.modes.marginType.value) return;
  if (!(await props.modes.setMarginType(next))) emit('changed');
}
async function onMode(value: unknown) {
  const next = value === 'HEDGE';
  if (next === props.modes.hedge.value) return;
  if (!(await props.modes.setHedge(next))) emit('changed');
}
</script>

<template>
  <Card class="flex flex-col gap-2 p-3" :aria-label="$t('futuresTrade.modes.title')">
    <div class="flex items-center justify-between gap-2 text-xs">
      <span class="text-muted-foreground">{{ $t('futuresTrade.modes.marginType') }}</span>
      <Tabs :model-value="modes.marginType.value ?? ''" @update:model-value="onMargin">
        <TabsList class="h-8">
          <TabsTrigger value="ISOLATED" :disabled="modes.saving.value">{{
            $t('futuresTrade.modes.margin.ISOLATED')
          }}</TabsTrigger>
          <TabsTrigger value="CROSS" :disabled="modes.saving.value">{{
            $t('futuresTrade.modes.margin.CROSS')
          }}</TabsTrigger>
        </TabsList>
      </Tabs>
    </div>
    <div class="flex items-center justify-between gap-2 text-xs">
      <span class="text-muted-foreground">{{ $t('futuresTrade.modes.positionMode') }}</span>
      <Tabs
        :model-value="modes.hedge.value === null ? '' : modes.hedge.value ? 'HEDGE' : 'ONE_WAY'"
        @update:model-value="onMode"
      >
        <TabsList class="h-8">
          <TabsTrigger value="ONE_WAY" :disabled="modes.saving.value">{{
            $t('futuresTrade.modes.mode.ONE_WAY')
          }}</TabsTrigger>
          <TabsTrigger value="HEDGE" :disabled="modes.saving.value">{{
            $t('futuresTrade.modes.mode.HEDGE')
          }}</TabsTrigger>
        </TabsList>
      </Tabs>
    </div>
    <p class="text-xs text-muted-foreground">{{ $t('futuresTrade.modes.hint') }}</p>
    <SharedFormError :message="modesError(modes.failure.value)" />
  </Card>
</template>
