<script setup lang="ts">
import { onMounted } from 'vue';
import { useHead, useI18n } from '#imports';
import { LeaderboardGrid, useLeaderboard } from '~/features/copy-leaderboard';

/** XUI-18: copy-trading home, the leaderboard of public portfolios. */
const { t } = useI18n();
const state = useLeaderboard();

useHead({ title: () => t('app.copy.title') });
onMounted(state.refresh);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header>
      <h1 class="text-2xl font-extrabold">{{ $t('app.copy.title') }}</h1>
      <p class="text-sm text-muted-foreground">{{ $t('app.copy.subtitle') }}</p>
    </header>
    <LeaderboardGrid :state="state" />
  </section>
</template>
