<script setup lang="ts">
/**
 * App Store / Google Play buttons: ink tiles per the store guidelines (never
 * grey, so they never read as disabled). Until a listing exists (no URL
 * configured) a badge renders as an inert "coming soon" tile rather than a
 * dead link.
 */
import { useStoreLinks } from '../composables/use-store-links';
import { Button } from '~/shared/ui/button';

withDefaults(defineProps<{ align?: 'center' | 'start' }>(), { align: 'center' });

const stores = useStoreLinks();
</script>

<template>
  <ul
    class="flex flex-wrap gap-3"
    :class="align === 'start' ? 'justify-center sm:justify-start' : 'justify-center'"
  >
    <li v-for="store in stores" :key="store.key">
      <Button
        :as="store.url ? 'a' : 'div'"
        :href="store.url || undefined"
        :rel="store.url ? 'noopener' : undefined"
        :aria-disabled="store.url ? undefined : 'true'"
        variant="store"
        size="store"
        :class="store.url ? '' : 'cursor-default hover:opacity-100 active:scale-100'"
      >
        <svg
          v-if="store.key === 'appStore'"
          viewBox="0 0 24 24"
          fill="currentColor"
          class="size-5.5"
          aria-hidden="true"
        >
          <path
            d="M16.4 12.6c0-2.4 2-3.5 2-3.6-1.1-1.6-2.8-1.8-3.4-1.8-1.4-.1-2.8.9-3.5.9s-1.8-.9-3-.8C7 7.3 5.6 8.2 4.8 9.6c-1.7 2.9-.4 7.2 1.2 9.5.8 1.1 1.7 2.4 2.9 2.3 1.2 0 1.6-.7 3-.7s1.8.7 3 .7c1.3 0 2.1-1.1 2.8-2.3.9-1.3 1.3-2.5 1.3-2.6 0 0-2.6-1-2.6-3.9zM14.1 5.6c.6-.8 1.1-1.9 1-3-.9 0-2.1.6-2.7 1.4-.6.7-1.1 1.8-1 2.9 1 .1 2.1-.5 2.7-1.3z"
          />
        </svg>
        <svg v-else viewBox="0 0 24 24" fill="currentColor" class="size-5.5" aria-hidden="true">
          <path
            d="M4 3l10.5 9L4 21c-.4-.2-.6-.6-.6-1.1V4.1c0-.5.2-.9.6-1.1zm11.6 10L18 15.3l-10.6 6zM18 8.7l-2.4 2.3L7.4 2.7zM19 9.3l2.4 1.4c.8.5.8 1.6 0 2.1L19 14.2 16.6 12z"
          />
        </svg>
        <span class="flex flex-col leading-tight">
          <span class="text-3xs font-semibold opacity-70">
            {{ store.url ? $t(`marketing.stores.${store.key}.kicker`) : $t('marketing.stores.comingSoon') }}
          </span>
          <span class="text-15 font-bold">{{ $t(`marketing.stores.${store.key}.name`) }}</span>
        </span>
      </Button>
    </li>
  </ul>
</template>
