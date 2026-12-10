<script setup lang="ts">
import { useMounted } from '@vueuse/core';
import { PUBLIC_NAV, ROUTES } from '~/core/navigation/routes';
import { useSessionStore } from '~/core/session/session-store';
import { computed } from 'vue';
import { useLocalePath, useRoute } from '#imports';
import { NuxtLink } from '#components';
import SharedAppLogo from '~/shared/components/app-logo.vue';
import SharedColorModeToggle from '~/shared/components/color-mode-toggle.vue';
import SharedLanguageSwitcher from '~/shared/components/language-switcher.vue';
import { Button } from '~/shared/ui/button';

const route = useRoute();
const localePath = useLocalePath();
const session = useSessionStore();

// WEB-12h: "Open app" for a signed-in member; the server renders "Sign in",
// so wait until mounted to keep hydration matching.
const mounted = useMounted();
const signedIn = computed(() => mounted.value && session.status === 'signedIn');
</script>

<template>
  <header class="sticky top-0 z-(--z-sticky) border-b border-border bg-popover">
    <div class="mx-auto flex h-16 max-w-7xl items-center gap-4 px-4 sm:px-6">
      <SharedAppLogo :to="localePath({ path: ROUTES.public.home })" />

      <nav class="ml-4 hidden items-center gap-1 md:flex" :aria-label="$t('nav.public.label')">
        <NuxtLink
          v-for="item in PUBLIC_NAV"
          :key="item.to"
          :to="localePath({ path: item.to })"
          class="rounded-md px-3 py-2 text-sm font-medium transition-colors"
          :class="
            route.path === localePath({ path: item.to })
              ? 'text-foreground'
              : 'text-soft-foreground hover:bg-secondary hover:text-foreground'
          "
        >
          {{ $t(item.labelKey) }}
        </NuxtLink>
      </nav>

      <div class="ml-auto flex items-center gap-2">
        <SharedLanguageSwitcher />
        <SharedColorModeToggle class="size-9" />
        <Button v-if="signedIn" as-child variant="primary" size="sm">
          <NuxtLink :to="ROUTES.app.home">{{ $t('auth.openApp') }}</NuxtLink>
        </Button>
        <template v-else>
          <Button as-child variant="outline" size="sm">
            <NuxtLink :to="ROUTES.auth.signIn">{{ $t('auth.signIn') }}</NuxtLink>
          </Button>
          <Button as-child variant="primary" size="sm" class="hidden sm:inline-flex">
            <NuxtLink :to="ROUTES.auth.signIn">{{ $t('marketing.getStarted') }}</NuxtLink>
          </Button>
        </template>
      </div>
    </div>
  </header>
</template>
