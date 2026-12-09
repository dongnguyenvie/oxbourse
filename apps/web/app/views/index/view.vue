<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { usePublicSeo } from '~/features/marketing';
import { useI18n, useLocalePath } from '#imports';
import { NuxtLink } from '#components';
import { Button } from '~/shared/ui/button';

const { t } = useI18n();
const localePath = useLocalePath();

usePublicSeo(() => ({ title: t('marketing.tagline'), description: t('marketing.description') }));
</script>

<template>
  <section class="mx-auto flex max-w-3xl flex-col items-center px-4 py-20 text-center sm:px-6">
    <h1 class="font-display text-4xl font-extrabold tracking-tight text-foreground sm:text-5xl">
      {{ $t('marketing.title') }}
    </h1>
    <p class="mt-4 max-w-xl text-lg text-soft-foreground">{{ $t('marketing.subtitle') }}</p>
    <Button as-child class="mt-8">
      <NuxtLink :to="localePath({ path: ROUTES.auth.signIn })">{{ $t('marketing.signIn') }}</NuxtLink>
    </Button>
  </section>
</template>
