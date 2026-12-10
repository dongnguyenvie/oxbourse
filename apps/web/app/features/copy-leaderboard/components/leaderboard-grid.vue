<script setup lang="ts">
import { LeaderboardPeriod, LeaderboardSort } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { ROUTES } from '~/core/navigation/routes';
import EmptyState from '~/shared/components/empty-state.vue';
import SharedFormError from '~/shared/components/form-error.vue';
import LoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Skeleton } from '~/shared/ui/skeleton';
import type { LeaderboardState } from '../composables/use-leaderboard';
import LeadTraderCard from './lead-trader-card.vue';

/**
 * XUI-18 (CPY-41, CPY-42): period switch, sort select, the cards and "Load more". Loading, empty
 * and failed are three different states.
 */
const props = defineProps<{ state: LeaderboardState }>();
const leaderboardError = useErrorMessage('copyLeaderboard');
const periods = Object.values(LeaderboardPeriod);
const sorts = Object.values(LeaderboardSort);
</script>

<template>
  <section class="flex flex-col gap-4" :aria-label="$t('copyLeaderboard.title')">
    <div class="flex flex-wrap items-center gap-3">
      <div class="flex gap-1" role="group" :aria-label="$t('copyLeaderboard.periodLabel')">
        <Button
          v-for="p in periods"
          :key="p"
          type="button"
          size="sm"
          :variant="props.state.period.value === p ? 'default' : 'outline'"
          :aria-pressed="props.state.period.value === p"
          @click="props.state.period.value = p"
        >
          {{ $t(`copyLeaderboard.period.${p}`) }}
        </Button>
      </div>
      <div class="ml-auto flex items-center gap-2">
        <span class="text-sm text-muted-foreground">{{ $t('copyLeaderboard.sortLabel') }}</span>
        <Select
          :model-value="props.state.sort.value"
          @update:model-value="(v: unknown) => (props.state.sort.value = v as LeaderboardSort)"
        >
          <SelectTrigger class="w-40"><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem v-for="s in sorts" :key="s" :value="s">
              {{ $t(`copyLeaderboard.sort.${s}`) }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
    </div>

    <LoadError
      v-if="props.state.failure.value && !props.state.loaded.value"
      :message="leaderboardError(props.state.failure.value)"
      @retry="props.state.refresh"
    />
    <div
      v-else-if="!props.state.loaded.value"
      class="grid gap-3 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4"
    >
      <Skeleton v-for="n in 6" :key="n" class="h-44 rounded-xl" />
    </div>
    <EmptyState v-else-if="!props.state.entries.value.length" :title="$t('copyLeaderboard.empty')" />
    <template v-else>
      <div class="grid gap-3 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
        <LeadTraderCard
          v-for="e in props.state.entries.value"
          :key="e.portfolioId"
          :entry="e"
          :period="props.state.period.value"
          :to="ROUTES.app.copyLeadTraderDetail(e.portfolioId)"
        />
      </div>
      <SharedFormError :message="leaderboardError(props.state.loadMoreError.value)" />
      <div v-if="props.state.hasMore.value" class="flex justify-center">
        <Button
          type="button"
          variant="outline"
          :disabled="props.state.loading.value"
          @click="props.state.loadMore"
        >
          {{ $t('copyLeaderboard.loadMore') }}
        </Button>
      </div>
    </template>
  </section>
</template>
