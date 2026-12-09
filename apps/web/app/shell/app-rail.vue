<script setup lang="ts">
import { APP_NAV, ROUTES } from '~/core/navigation/routes';
import { APP_NAV_ICONS } from '~/core/navigation/nav-icons';
import { useRoute } from '#imports';
import { NuxtLink } from '#components';
import SharedAppLogo from '~/shared/components/app-logo.vue';
import SharedColorModeToggle from '~/shared/components/color-mode-toggle.vue';
import SharedLanguageSwitcher from '~/shared/components/language-switcher.vue';

const route = useRoute();

/** The path a nav item is active under: `match` when the item links to one page of a section. */
function navPath(item: { to: string; match?: string }) {
  return item.match ?? item.to;
}

function isActive(path: string) {
  return route.path === path || route.path.startsWith(`${path}/`);
}
</script>

<template>
  <aside class="sticky top-0 h-[100dvh] w-64 shrink-0 flex-col border-r border-border bg-card px-3 py-5">
    <div class="px-2">
      <SharedAppLogo :to="ROUTES.app.home" />
    </div>

    <nav class="mt-6 flex-1" :aria-label="$t('nav.app.label')">
      <ul class="space-y-1">
        <li v-for="item in APP_NAV" :key="item.to">
          <NuxtLink
            :to="item.to"
            class="flex items-center gap-3 rounded-full px-4 py-2.5 text-sm font-bold transition-colors"
            :class="
              isActive(navPath(item))
                ? 'bg-accent text-accent-foreground'
                : 'text-soft-foreground hover:bg-muted hover:text-foreground'
            "
            :aria-current="isActive(navPath(item)) ? 'page' : undefined"
          >
            <component :is="APP_NAV_ICONS[item.icon]" class="size-5" />
            {{ $t(item.labelKey) }}
          </NuxtLink>
        </li>
      </ul>
    </nav>

    <div class="flex items-center gap-1 px-1">
      <SharedLanguageSwitcher />
      <SharedColorModeToggle />
    </div>
  </aside>
</template>
