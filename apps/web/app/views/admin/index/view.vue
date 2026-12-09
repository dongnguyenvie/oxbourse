<script setup lang="ts">
import { useHead, useI18n } from '#imports';

/** Admin home: a placeholder until the exchange back office screens arrive. */
const { t } = useI18n();
useHead({ title: () => t('admin.dashboard.title') });
</script>

<template>
  <section class="w-full space-y-5">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.dashboard.title') }}</h1>
    <p class="text-muted-foreground">{{ $t('admin.dashboard.body') }}</p>
  </section>
</template>
