<script setup lang="ts">
import { PUBLIC_FOOTER_LINKS, ROUTES } from '~/core/navigation/routes';
import { useLocalePath } from '#imports';
import { NuxtLink } from '#components';
import SharedAppLogo from '~/shared/components/app-logo.vue';

const year = new Date().getFullYear();
const localePath = useLocalePath();
</script>

<template>
  <footer class="border-t border-border bg-secondary/60">
    <div
      class="mx-auto flex max-w-6xl flex-col gap-5 px-4 py-10 sm:flex-row sm:items-center sm:justify-between sm:px-6"
    >
      <div class="flex flex-col gap-2">
        <SharedAppLogo :to="localePath({ path: ROUTES.public.home })" />
        <p class="text-sm text-muted-foreground">{{ $t('footer.copyright', { year }) }}</p>
      </div>
      <nav :aria-label="$t('footer.label')">
        <ul class="flex flex-wrap gap-x-5 gap-y-2">
          <li v-for="link in PUBLIC_FOOTER_LINKS" :key="link.to">
            <NuxtLink
              :to="localePath({ path: link.to })"
              class="text-sm font-semibold text-soft-foreground hover:text-foreground"
            >
              {{ $t(link.labelKey) }}
            </NuxtLink>
          </li>
        </ul>
      </nav>
    </div>
  </footer>
</template>
