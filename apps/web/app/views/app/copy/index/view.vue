<script setup lang="ts">
import { onMounted } from 'vue';
import { NuxtLink } from '#components';
import { useHead, useI18n } from '#imports';
import { ROUTES } from '~/core/navigation/routes';
import { LeaderboardGrid, useLeaderboard } from '~/features/copy-leaderboard';
import { Button } from '~/shared/ui/button';

/** XUI-18: copy-trading home, the leaderboard of public portfolios. */
const { t } = useI18n();
const state = useLeaderboard();

useHead({ title: () => t('app.copy.title') });
onMounted(state.refresh);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <h1 class="text-2xl font-extrabold">{{ $t('app.copy.title') }}</h1>
        <p class="text-sm text-muted-foreground">{{ $t('app.copy.subtitle') }}</p>
      </div>
      <div class="flex gap-2">
        <Button as-child variant="outline" size="sm">
          <NuxtLink :to="ROUTES.app.copyMine">{{ $t('copyDesk.nav.mine') }}</NuxtLink>
        </Button>
        <Button as-child variant="outline" size="sm">
          <NuxtLink :to="ROUTES.app.copyLead">{{ $t('copyDesk.nav.lead') }}</NuxtLink>
        </Button>
      </div>
    </header>
    <LeaderboardGrid :state="state" />
  </section>
</template>
