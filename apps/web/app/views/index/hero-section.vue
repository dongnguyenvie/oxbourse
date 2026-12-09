<script setup lang="ts">
import { Check, Heart, ShieldCheck, Sparkles, Star, User } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { NuxtLink } from '#components';
import { MarketingDemoNotice, MarketingStoreBadges } from '~/features/marketing';
import { Button } from '~/shared/ui/button';
import { Chip } from '~/shared/ui/chip';

/** Social-proof dots: decorative tiles in the semantic colours, no stock faces. */
const proofDots = [
  { icon: Heart, tile: 'bg-brand' },
  { icon: Star, tile: 'bg-info' },
  { icon: Check, tile: 'bg-plum' },
  { icon: ShieldCheck, tile: 'bg-like' },
] as const;
</script>

<template>
  <section class="relative overflow-hidden">
    <div
      class="hf-hero-glow pointer-events-none absolute -top-48 -right-40 size-[38rem]"
      aria-hidden="true"
    />
    <div
      class="relative mx-auto grid max-w-6xl items-center gap-10 px-4 py-12 sm:px-6 md:py-20 lg:grid-cols-[1.05fr_0.95fr]"
    >
      <div class="text-center sm:text-left">
        <MarketingDemoNotice class="mb-6" />
        <Chip selected>
          <Sparkles aria-hidden="true" />
          {{ $t('marketing.hero.badge') }}
        </Chip>
        <i18n-t
          keypath="marketing.hero.title"
          tag="h1"
          class="mt-4 font-display text-[2.375rem] leading-[1.1] font-bold text-foreground sm:text-5xl lg:text-6xl"
        >
          <template #highlight>
            <em class="text-brand not-italic">{{ $t('marketing.hero.highlight') }}</em>
          </template>
        </i18n-t>
        <p class="mx-auto mt-5 max-w-md text-lg text-soft-foreground sm:mx-0">
          {{ $t('marketing.subtitle') }}
        </p>

        <div class="mt-7 flex flex-col items-center gap-3 sm:flex-row sm:flex-wrap sm:items-center">
          <Button as-child variant="primary">
            <NuxtLink :to="ROUTES.auth.signIn">{{ $t('marketing.useOnWeb') }}</NuxtLink>
          </Button>
          <MarketingStoreBadges align="start" />
        </div>

        <div class="mt-7 flex flex-col items-center gap-3 text-13 text-muted-foreground sm:flex-row">
          <div class="flex" aria-hidden="true">
            <span
              v-for="(dot, index) in proofDots"
              :key="index"
              class="flex size-7.5 items-center justify-center rounded-full border-2 border-card text-white"
              :class="[dot.tile, index > 0 && '-ml-2']"
            >
              <component :is="dot.icon" class="size-3.5" />
            </span>
          </div>
          <span>{{ $t('marketing.hero.proof') }}</span>
        </div>
      </div>

      <!-- Product visual: a stacked member card with message / photo badges. -->
      <div
        class="relative mx-auto h-[26rem] w-full max-w-[26rem] sm:h-[29rem]"
        role="img"
        :aria-label="$t('marketing.hero.visualLabel')"
      >
        <div
          class="absolute top-2.5 left-[12%] h-[23rem] w-[16.5rem] -rotate-6 rounded-xl bg-plum shadow-lg sm:h-[26rem] sm:w-[18.75rem]"
        />
        <div
          class="absolute top-7.5 left-[24%] flex h-[23rem] w-[16.5rem] rotate-4 flex-col justify-end overflow-hidden rounded-xl bg-brand shadow-lg sm:h-[26rem] sm:w-[18.75rem]"
        >
          <User
            class="absolute top-[18%] left-1/2 size-40 -translate-x-1/2 text-white/30"
            stroke-width="1.25"
          />
          <div class="relative bg-linear-to-b from-transparent to-black/60 px-4.5 pt-15 pb-4.5 text-white">
            <p class="text-2xl font-extrabold">
              {{ $t('marketing.hero.card.name') }}
              <span class="font-medium">{{ $t('marketing.hero.card.age') }}</span>
            </p>
            <p class="text-13 opacity-90">{{ $t('marketing.hero.card.meta') }}</p>
          </div>
        </div>
        <div
          class="absolute top-[15.5rem] left-0 flex items-center gap-2.5 rounded-2xl bg-card px-3.5 py-2.5 text-13 font-bold text-foreground shadow-md"
        >
          <span class="flex size-7.5 items-center justify-center rounded-[0.625rem] bg-brand text-white">
            <Heart class="size-4 fill-current" />
          </span>
          {{ $t('marketing.hero.message') }}
        </div>
        <div
          class="absolute top-17 right-0 flex items-center gap-2.5 rounded-2xl bg-card px-3.5 py-2.5 text-13 font-bold text-foreground shadow-md"
        >
          <span class="flex size-7.5 items-center justify-center rounded-[0.625rem] bg-info text-white">
            <Star class="size-4 fill-current" />
          </span>
          {{ $t('marketing.hero.photo') }}
        </div>
      </div>
    </div>
  </section>
</template>
