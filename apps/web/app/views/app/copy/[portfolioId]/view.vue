<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { NuxtLink } from '#components';
import { useHead, useI18n } from '#imports';
import { ErrorCode } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { ROUTES } from '~/core/navigation/routes';
import { FollowDialog } from '~/features/copy-desk';
import { LeadTraderProfile, useLeadTrader } from '~/features/copy-leaderboard';
import EmptyState from '~/shared/components/empty-state.vue';
import LoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';

/** XUI-18: the lead trader page (CPY-43); a missing, private or hidden portfolio shows "not found". */
const props = defineProps<{ portfolioId: string }>();
const { t } = useI18n();
const leadError = useErrorMessage('copyLeaderboard');
const state = useLeadTrader(() => props.portfolioId);
const followOpen = ref(false);

useHead({ title: () => state.trader.value?.nickname ?? t('app.copy.title') });
onMounted(state.refresh);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header>
      <Button as-child variant="ghost" size="sm">
        <NuxtLink :to="ROUTES.app.copy">{{ $t('copyLeaderboard.back') }}</NuxtLink>
      </Button>
    </header>
    <EmptyState
      v-if="state.failure.value?.code === ErrorCode.NOT_FOUND"
      :title="$t('copyLeaderboard.notFound')"
    />
    <LoadError
      v-else-if="state.failure.value && !state.loaded.value"
      :message="leadError(state.failure.value)"
      @retry="state.refresh"
    />
    <div v-else-if="!state.trader.value" class="flex flex-col gap-4">
      <Skeleton class="h-40 rounded-xl" />
      <Skeleton class="h-40 rounded-xl" />
    </div>
    <template v-else>
      <div v-if="state.trader.value.status === 'active'" class="flex justify-end">
        <Button type="button" @click="followOpen = true">{{ $t('copyDesk.follow.button') }}</Button>
      </div>
      <LeadTraderProfile :trader="state.trader.value" />
      <FollowDialog v-model:open="followOpen" :trader="state.trader.value" />
    </template>
  </section>
</template>
