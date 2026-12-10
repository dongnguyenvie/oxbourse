<script setup lang="ts">
import { APP_NAV, ROUTES } from '~/core/navigation/routes';
import { APP_NAV_ICONS } from '~/core/navigation/nav-icons';
import { useRoute } from '#imports';
import { NuxtLink } from '#components';

const route = useRoute();

function under(path: string) {
  return route.path === path || route.path.startsWith(`${path}/`);
}

/** The active tab is the one whose path the route sits under. */
/** The path a nav item is active under: `match` when the item links to one page of a section. */
function navPath(item: { to: string; match?: string }) {
  return item.match ?? item.to;
}

function isActive(path: string) {
  return under(path);
}
</script>

<template>
  <nav
    class="fixed inset-x-0 bottom-0 z-(--z-sticky) border-t border-border bg-card pb-[env(safe-area-inset-bottom)]"
    :aria-label="$t('nav.app.label')"
  >
    <ul class="grid h-16 auto-cols-fr grid-flow-col">
      <li v-for="item in APP_NAV" :key="item.to">
        <NuxtLink
          :to="item.to"
          class="flex h-full flex-col items-center justify-center gap-0.5 text-2xs font-bold transition-colors"
          :class="isActive(navPath(item)) ? 'text-primary' : 'text-muted-foreground hover:text-foreground'"
          :aria-current="isActive(navPath(item)) ? 'page' : undefined"
        >
          <span class="relative">
            <component :is="APP_NAV_ICONS[item.icon]" class="size-6" />
          </span>
          <span>{{ $t(item.labelKey) }}</span>
        </NuxtLink>
      </li>
    </ul>
  </nav>
</template>
