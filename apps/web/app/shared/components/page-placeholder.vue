<script setup lang="ts">
import type { Component } from 'vue';
import { computed } from 'vue';
import { useHead, useI18n } from '#imports';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import { Card } from '~/shared/ui/card';

/**
 * Skeleton page: a title plus an empty state, both from i18n. Every route in
 * the skeleton renders one of these until its feature ticket replaces it.
 * `i18nKey` names a block in i18n/locales (`admin.banList`) with `title`,
 * `emptyTitle` and `emptyBody`.
 */
const props = defineProps<{ i18nKey: string; icon?: Component; params?: Record<string, string> }>();

const { t } = useI18n();
const title = computed(() => t(`${props.i18nKey}.title`, props.params ?? {}));

useHead({ title: () => title.value });
</script>

<template>
  <section class="w-full">
    <h1 class="text-2xl font-extrabold tracking-tight text-foreground">{{ title }}</h1>
    <Card class="mt-6 py-0">
      <SharedEmptyState
        :icon="icon"
        :title="$t(`${i18nKey}.emptyTitle`)"
        :description="$t(`${i18nKey}.emptyBody`)"
      >
        <slot />
      </SharedEmptyState>
    </Card>
  </section>
</template>
