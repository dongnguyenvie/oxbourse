<script setup lang="ts">
import { ref, watch } from 'vue';
import { Ellipsis, LifeBuoy } from 'lucide-vue-next';
import { APP_MORE, APP_TABS, ROUTES } from '~/core/navigation/routes';
import { APP_NAV_ICONS } from '~/core/navigation/nav-icons';
import { useRoute } from '#imports';
import { NuxtLink } from '#components';
import SharedColorModeToggle from '~/shared/components/color-mode-toggle.vue';
import SharedLanguageSwitcher from '~/shared/components/language-switcher.vue';
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '~/shared/ui/sheet';

/**
 * WSH-32, XUI-30: the phone tab bar. Five cells at most (four tabs and `More`), so no label
 * wraps at 375 px in EN or VI; `More` opens a bottom sheet with the other app screens, support,
 * the language and the colour mode (the rail's footer, which phones do not show).
 */
const route = useRoute();
const moreOpen = ref(false);

/** The path a nav item is active under: `match` when the item links to one page of a section. */
function navPath(item: { to: string; match?: string }) {
  return item.match ?? item.to;
}

/** The active tab is the one whose path the route sits under. */
function isActive(path: string) {
  return route.path === path || route.path.startsWith(`${path}/`);
}

/** A `More` item is active under its own path (`match` for one-symbol links such as Binary). */
function itemActive(item: { to: string; match?: string }) {
  return isActive(navPath(item));
}

const moreActive = () => APP_MORE.some(itemActive);

watch(
  () => route.fullPath,
  () => {
    moreOpen.value = false;
  },
);
</script>

<template>
  <!-- One root, so the layout's `md:hidden` applies. -->
  <div>
    <nav
      class="fixed inset-x-0 bottom-0 z-(--z-sticky) border-t border-border bg-card pb-[env(safe-area-inset-bottom)]"
      :aria-label="$t('nav.app.label')"
    >
      <ul class="grid h-16 grid-cols-5" data-testid="app-tabs">
        <li v-for="item in APP_TABS" :key="item.to" class="min-w-0">
          <NuxtLink
            :to="item.to"
            class="flex h-full flex-col items-center justify-center gap-0.5 px-0.5 text-2xs font-bold transition-colors"
            :class="isActive(navPath(item)) ? 'text-link' : 'text-muted-foreground hover:text-foreground'"
            :aria-current="isActive(navPath(item)) ? 'page' : undefined"
          >
            <component :is="APP_NAV_ICONS[item.icon]" class="size-6" aria-hidden="true" />
            <span class="max-w-full truncate">{{ $t(item.labelKey) }}</span>
          </NuxtLink>
        </li>
        <li class="min-w-0">
          <button
            type="button"
            class="flex h-full w-full flex-col items-center justify-center gap-0.5 px-0.5 text-2xs font-bold transition-colors"
            :class="moreActive() ? 'text-link' : 'text-muted-foreground hover:text-foreground'"
            :aria-expanded="moreOpen"
            aria-haspopup="dialog"
            @click="moreOpen = true"
          >
            <Ellipsis class="size-6" aria-hidden="true" />
            <span class="max-w-full truncate">{{ $t('nav.app.more') }}</span>
          </button>
        </li>
      </ul>
    </nav>

    <Sheet v-model:open="moreOpen">
      <SheetContent side="bottom" class="theme-app rounded-t-2xl pb-[calc(1rem+env(safe-area-inset-bottom))]">
        <SheetHeader>
          <SheetTitle>{{ $t('nav.app.more') }}</SheetTitle>
          <SheetDescription class="sr-only">{{ $t('nav.app.moreDescription') }}</SheetDescription>
        </SheetHeader>
        <ul class="flex flex-col gap-1 px-4" data-testid="app-more">
          <li v-for="item in APP_MORE" :key="item.to">
            <NuxtLink
              :to="item.to"
              class="flex min-h-12 items-center gap-3 rounded-md px-3 text-sm font-medium transition-colors"
              :class="
                itemActive(item)
                  ? 'bg-accent text-link'
                  : 'text-soft-foreground hover:bg-accent hover:text-foreground'
              "
              :aria-current="itemActive(item) ? 'page' : undefined"
            >
              <component :is="APP_NAV_ICONS[item.icon]" class="size-5" aria-hidden="true" />
              {{ $t(item.labelKey) }}
            </NuxtLink>
          </li>
          <li>
            <NuxtLink
              :to="ROUTES.public.support"
              class="flex min-h-12 items-center gap-3 rounded-md px-3 text-sm font-medium text-soft-foreground transition-colors hover:bg-accent hover:text-foreground"
            >
              <LifeBuoy class="size-5" aria-hidden="true" />
              {{ $t('nav.public.support') }}
            </NuxtLink>
          </li>
        </ul>
        <div class="flex items-center gap-2 border-t border-border px-4 pt-3">
          <SharedLanguageSwitcher />
          <SharedColorModeToggle />
        </div>
      </SheetContent>
    </Sheet>
  </div>
</template>
