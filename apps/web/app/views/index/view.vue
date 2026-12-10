<script setup lang="ts">
import { CandlestickChart, Check, Droplets, Timer, TrendingUp, Users } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { usePublicSeo } from '~/features/marketing';
import { MarketOverview, MarketTape, useSpotMarkets } from '~/features/spot-trade';
import { onMounted } from 'vue';
import { useI18n, useLocalePath } from '#imports';
import { NuxtLink } from '#components';
import { Button } from '~/shared/ui/button';

/**
 * The public Home (web-shell *Home*): hero with the call to action beside the market overview,
 * the products on one ledger, and a closing call to action to the demo faucet.
 */
const { t } = useI18n();
const localePath = useLocalePath();

usePublicSeo(() => ({ title: t('marketing.tagline'), description: t('marketing.description') }));

const markets = useSpotMarkets();
onMounted(() => void markets.refresh());

const POINTS = ['openSource', 'selfHosted', 'demo'] as const;
const FEATURES = [
  { key: 'spot', icon: CandlestickChart },
  { key: 'futures', icon: TrendingUp },
  { key: 'binary', icon: Timer },
  { key: 'copy', icon: Users },
  { key: 'faucet', icon: Droplets },
] as const;
</script>

<template>
  <div class="flex flex-col">
    <section
      class="mx-auto grid w-full max-w-7xl items-center gap-10 px-4 py-12 sm:px-6 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)] lg:gap-16 lg:py-20"
    >
      <div class="flex flex-col gap-5">
        <h1
          class="text-4xl leading-[1.05] font-bold tracking-tight text-balance sm:text-5xl lg:text-[3.25rem]"
        >
          {{ $t('marketing.title') }}
        </h1>
        <p class="max-w-xl text-base text-muted-foreground sm:text-lg">{{ $t('marketing.subtitle') }}</p>
        <div class="flex flex-wrap gap-3">
          <Button as-child variant="primary" size="lg">
            <NuxtLink :to="localePath({ path: ROUTES.auth.signIn })" data-testid="home-get-started">{{
              $t('marketing.getStarted')
            }}</NuxtLink>
          </Button>
          <Button as-child variant="outline" size="lg">
            <NuxtLink :to="ROUTES.app.tradeSpotDetail('BTCUSDT')">{{ $t('marketing.tradeNow') }}</NuxtLink>
          </Button>
        </div>
        <ul class="flex flex-wrap gap-x-6 gap-y-2 text-13 text-muted-foreground">
          <li v-for="point in POINTS" :key="point" class="flex items-center gap-1.5">
            <Check class="size-4 text-up" aria-hidden="true" />
            {{ $t(`marketing.points.${point}`) }}
          </li>
        </ul>
      </div>
      <MarketOverview :markets="markets" />
    </section>

    <MarketTape :markets="markets" />

    <section class="border-b border-border bg-popover">
      <div class="mx-auto w-full max-w-7xl px-4 py-12 sm:px-6 lg:py-16">
        <h2 class="text-2xl font-bold tracking-tight sm:text-3xl">{{ $t('marketing.products.title') }}</h2>
        <p class="mt-1.5 text-muted-foreground">{{ $t('marketing.products.subtitle') }}</p>
        <ul class="mt-6 grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
          <li v-for="f in FEATURES" :key="f.key">
            <NuxtLink
              :to="localePath({ path: ROUTES.auth.signIn })"
              class="flex h-full flex-col gap-2.5 rounded-lg border border-border bg-card p-5 transition-colors outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring"
              :data-testid="`home-product-${f.key}`"
            >
              <span class="flex size-10 items-center justify-center rounded-md bg-primary/12 text-link">
                <component :is="f.icon" class="size-5" aria-hidden="true" />
              </span>
              <span class="text-base font-semibold">{{ $t(`marketing.products.${f.key}.title`) }}</span>
              <span class="text-13 text-muted-foreground">{{ $t(`marketing.products.${f.key}.body`) }}</span>
            </NuxtLink>
          </li>
        </ul>
      </div>
    </section>

    <section class="mx-auto w-full max-w-7xl px-4 py-12 sm:px-6 lg:py-16">
      <div
        class="flex flex-col items-start justify-between gap-5 rounded-lg border border-border bg-card p-6 sm:p-8 md:flex-row md:items-center"
      >
        <div>
          <h2 class="text-26 font-bold tracking-tight">{{ $t('marketing.cta.title') }}</h2>
          <p class="mt-1 text-muted-foreground">{{ $t('marketing.cta.body') }}</p>
        </div>
        <Button as-child variant="primary" size="lg" class="shrink-0">
          <NuxtLink :to="localePath({ path: ROUTES.auth.signIn })">{{ $t('marketing.cta.action') }}</NuxtLink>
        </Button>
      </div>
    </section>
  </div>
</template>
