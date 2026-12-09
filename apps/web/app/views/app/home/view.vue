<script setup lang="ts">
import { Images, MessageCircle, Settings, ShieldCheck } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { Card, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';

/** Where sign-in lands: a welcome and one link per demo screen. */
const { t } = useI18n();
useHead({ title: () => t('app.home.title') });

const LINKS = [
  { key: 'chats', to: ROUTES.app.chats, icon: MessageCircle },
  { key: 'gallery', to: ROUTES.app.gallery, icon: Images },
  { key: 'safety', to: ROUTES.app.safety, icon: ShieldCheck },
  { key: 'settings', to: ROUTES.app.settings, icon: Settings },
] as const;
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex flex-col gap-1">
      <h1 class="text-2xl font-extrabold">{{ $t('app.home.title') }}</h1>
      <p class="text-muted-foreground">{{ $t('app.home.welcome') }}</p>
    </header>

    <ul class="grid gap-4 sm:grid-cols-2">
      <li v-for="link in LINKS" :key="link.key">
        <NuxtLink :to="link.to" class="block rounded-xl focus-visible:outline-2 focus-visible:outline-ring">
          <Card class="h-full transition-colors hover:bg-muted">
            <CardHeader>
              <CardTitle class="flex items-center gap-2">
                <component :is="link.icon" class="size-5" />
                {{ $t(`app.home.links.${link.key}.title`) }}
              </CardTitle>
              <CardDescription>{{ $t(`app.home.links.${link.key}.body`) }}</CardDescription>
            </CardHeader>
          </Card>
        </NuxtLink>
      </li>
    </ul>
  </section>
</template>
