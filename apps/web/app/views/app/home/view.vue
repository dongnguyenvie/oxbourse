<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { CandlestickChart, Droplets, Timer, TrendingUp, Users, Wallet } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { useFaucetStore } from '~/features/faucet';
import { MarketOverview, useSpotMarkets } from '~/features/spot-trade';

/** XUI-27: where sign-in lands, with a link to each demo screen. */
const { t } = useI18n();
useHead({ title: () => t('app.home.title') });

const faucet = useFaucetStore();
const markets = useSpotMarkets();
onMounted(() => {
  if (!faucet.loaded) void faucet.refresh();
  void markets.refresh();
});

const links = computed(() => [
  { key: 'spot', to: ROUTES.app.tradeSpotDetail('BTCUSDT'), icon: CandlestickChart },
  { key: 'futures', to: ROUTES.app.tradeFuturesDetail('BTCUSDTPERP'), icon: TrendingUp },
  { key: 'binary', to: ROUTES.app.tradeBinary('BTCUSDT'), icon: Timer },
  { key: 'copy', to: ROUTES.app.copy, icon: Users },
  { key: 'wallet', to: ROUTES.app.wallet, icon: Wallet },
  // the top-up lives on the wallet screen, only while the faucet is on (FCT-5)
  ...(faucet.enabled ? [{ key: 'faucet', to: ROUTES.app.wallet, icon: Droplets }] : []),
]);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex flex-col gap-1">
      <h1 class="text-2xl font-bold">{{ $t('app.home.title') }}</h1>
      <p class="text-muted-foreground">{{ $t('app.home.welcome') }}</p>
    </header>
    <ul class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
      <li v-for="link in links" :key="link.key">
        <NuxtLink
          :to="link.to"
          class="flex h-full items-start gap-3 rounded-lg border border-border bg-card p-4 transition-colors outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring"
          :data-testid="`home-${link.key}`"
        >
          <component :is="link.icon" class="mt-0.5 size-5 shrink-0 text-link" aria-hidden="true" />
          <span class="flex flex-col gap-1">
            <span class="font-semibold">{{ $t(`app.home.links.${link.key}.title`) }}</span>
            <span class="text-sm text-muted-foreground">{{ $t(`app.home.links.${link.key}.body`) }}</span>
          </span>
        </NuxtLink>
      </li>
    </ul>
    <MarketOverview :markets="markets" />
  </section>
</template>
