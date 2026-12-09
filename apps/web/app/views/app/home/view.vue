<script setup lang="ts">
import { useHead, useI18n } from '#imports';

/** Where sign-in lands: a placeholder until the exchange screens arrive. */
const { t } = useI18n();
useHead({ title: () => t('app.home.title') });
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex flex-col gap-1">
      <h1 class="text-2xl font-extrabold">{{ $t('app.home.title') }}</h1>
      <p class="text-muted-foreground">{{ $t('app.home.welcome') }}</p>
    </header>
  </section>
</template>
