<script setup lang="ts">
import { useI18n } from '#imports';
import { NuxtLayout, NuxtPage } from '#components';
import { useTitleTemplate } from '~/shared/composables/use-title-template';

const { t } = useI18n();
useTitleTemplate(() => t('brand.name'));
</script>

<template>
  <NuxtLayout>
    <NuxtPage />
  </NuxtLayout>
</template>
