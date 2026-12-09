<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { NuxtLink } from '#components';
</script>

<template>
  <!-- ACC-120: continuing is the acceptance for a new account. -->
  <i18n-t keypath="auth.legalNote" tag="p" class="text-center text-xs text-muted-foreground">
    <template #terms>
      <NuxtLink :to="ROUTES.public.terms" target="_blank" class="underline hover:text-foreground">{{
        $t('nav.public.terms')
      }}</NuxtLink>
    </template>
    <template #privacy>
      <NuxtLink :to="ROUTES.public.privacy" target="_blank" class="underline hover:text-foreground">{{
        $t('nav.public.privacy')
      }}</NuxtLink>
    </template>
  </i18n-t>
</template>
