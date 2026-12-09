<script setup lang="ts">
import { Check, Heart, MessageCircle, ShieldCheck } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { usePublicSeo, MarketingStoreBadges } from '~/features/marketing';
import HeroSection from './hero-section.vue';
import { useI18n, useLocalePath } from '#imports';
import { NuxtLink } from '#components';
import { Button } from '~/shared/ui/button';

const { t } = useI18n();
const localePath = useLocalePath();

usePublicSeo(() => ({ title: t('marketing.tagline'), description: t('marketing.description') }));

/** Each step gets its own colour (mockup section 02): brand, plum, like. */
const steps = [
  { key: 'join', icon: Heart, tile: 'bg-brand' },
  { key: 'connect', icon: Check, tile: 'bg-plum' },
  { key: 'chat', icon: MessageCircle, tile: 'bg-like-gradient' },
] as const;

const promises = ['block', 'report', 'verified', 'private'] as const;
</script>

<template>
  <div>
    <HeroSection />

    <section class="mx-auto max-w-6xl px-4 pb-16 sm:px-6" aria-labelledby="how-title">
      <h2 id="how-title" class="text-center font-display text-3xl font-bold text-foreground sm:text-4xl">
        {{ $t('marketing.how.title') }}
      </h2>
      <ol class="mt-8 grid gap-4 md:grid-cols-3">
        <li
          v-for="(step, index) in steps"
          :key="step.key"
          class="rounded-xl border border-border bg-secondary p-5.5"
        >
          <span
            class="flex size-11 items-center justify-center rounded-[0.875rem] text-white"
            :class="step.tile"
          >
            <component :is="step.icon" class="size-5.5" />
          </span>
          <h3 class="mt-3.5 text-base font-bold text-foreground">
            {{ index + 1 }}. {{ $t(`marketing.how.${step.key}.title`) }}
          </h3>
          <p class="mt-1.5 text-sm text-soft-foreground">{{ $t(`marketing.how.${step.key}.body`) }}</p>
        </li>
      </ol>
    </section>

    <section class="mx-auto max-w-6xl px-4 pb-16 sm:px-6" aria-labelledby="safety-title">
      <div
        class="grid gap-8 rounded-xl border border-border bg-card p-6 shadow-sm sm:p-10 md:grid-cols-2 md:items-center"
      >
        <div>
          <span class="flex size-11 items-center justify-center rounded-[0.875rem] bg-plum text-white">
            <ShieldCheck class="size-5.5" />
          </span>
          <h2 id="safety-title" class="mt-4 font-display text-3xl font-bold text-foreground">
            {{ $t('marketing.safety.title') }}
          </h2>
          <p class="mt-3 text-soft-foreground">{{ $t('marketing.safety.body') }}</p>
          <Button as-child variant="link" class="mt-2 h-auto px-0">
            <NuxtLink :to="localePath({ path: ROUTES.public.communityGuidelines })">{{
              $t('marketing.safety.link')
            }}</NuxtLink>
          </Button>
        </div>
        <ul class="space-y-3">
          <li
            v-for="key in promises"
            :key="key"
            class="flex items-start gap-3 rounded-lg bg-secondary px-4 py-3"
          >
            <span
              class="mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full bg-like text-white"
              aria-hidden="true"
            >
              <Check class="size-3.5" stroke-width="3" />
            </span>
            <span class="text-sm font-medium text-foreground">{{
              $t(`marketing.safety.promises.${key}`)
            }}</span>
          </li>
        </ul>
      </div>
    </section>

    <section class="mx-auto max-w-6xl px-4 pb-20 text-center sm:px-6">
      <h2 class="font-display text-3xl font-bold text-foreground sm:text-4xl">
        {{ $t('marketing.final.title') }}
      </h2>
      <div class="mt-6">
        <MarketingStoreBadges />
      </div>
    </section>
  </div>
</template>
