<script setup lang="ts">
import { onMounted } from 'vue';
import { NuxtLink } from '#components';
import { useHead, useI18n } from '#imports';
import { ROUTES } from '~/core/navigation/routes';
import { MyCopiesPanel, useMyCopies } from '~/features/copy-desk';
import { Button } from '~/shared/ui/button';

/** XUI-20: my copies, one card per copy wallet. */
const { t } = useI18n();
const state = useMyCopies();

useHead({ title: () => t('copyDesk.mine.title') });
onMounted(state.refresh);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex flex-col gap-1">
      <Button as-child variant="ghost" size="sm" class="self-start">
        <NuxtLink :to="ROUTES.app.copy">{{ $t('copyLeaderboard.back') }}</NuxtLink>
      </Button>
      <h1 class="text-2xl font-extrabold">{{ $t('copyDesk.mine.title') }}</h1>
      <p class="text-sm text-muted-foreground">{{ $t('copyDesk.mine.subtitle') }}</p>
    </header>
    <MyCopiesPanel :state="state" />
  </section>
</template>
