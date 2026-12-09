<script setup lang="ts">
// Dev-only design-system preview: every semantic token, the type scale and all
// ui components rendered in the four scope × mode combinations side by side.
// Its sample copy is fixture data, not UI text, so it is not translated.
import ComponentShowcase from './component-showcase.vue';
import SwatchGrid from './swatch-grid.vue';
import TypeScale from './type-scale.vue';
import { onMounted, onUnmounted } from 'vue';
import { createError } from '#imports';

if (!import.meta.dev) {
  throw createError({ statusCode: 404, statusMessage: 'Page not found' });
}

const panels = [
  { title: 'App · Light', scope: 'theme-app', dark: false },
  { title: 'App · Dark', scope: 'theme-app', dark: true },
  { title: 'Admin · Light', scope: 'theme-admin', dark: false },
  { title: 'Admin · Dark', scope: 'theme-admin', dark: true },
] as const;

// Each panel simulates its own mode by locally adding/omitting a `.dark`
// class — but tokens cascade via descendant selectors (e.g.
// `.dark .theme-app`), so an ambient `.dark` already on
// <html> (the user's site-wide toggle) matches every panel's ancestor chain
// and wins by specificity, overriding the "Light" panels regardless of their
// local class. Force a light baseline while this page is mounted and
// restore the real preference on leave, so all four panels render true to
// their label independent of the current site-wide mode.
let hadAmbientDark = false;
onMounted(() => {
  hadAmbientDark = document.documentElement.classList.contains('dark');
  document.documentElement.classList.remove('dark');
});
onUnmounted(() => {
  if (hadAmbientDark) document.documentElement.classList.add('dark');
});
</script>

<template>
  <div class="min-h-screen bg-background p-6 text-foreground">
    <header class="mx-auto mb-6 max-w-[1800px]">
      <h1 class="text-2xl font-bold">Design system</h1>
      <p class="text-sm text-muted-foreground">
        Tokens · typography · components across both surface scopes and both modes. Dev-only — returns 404 in
        production builds. Tokens: assets/css/main.css
      </p>
    </header>

    <div class="mx-auto grid max-w-[1800px] gap-6 xl:grid-cols-2">
      <div v-for="panel in panels" :key="panel.title" :class="panel.dark ? 'dark' : ''">
        <section
          :class="panel.scope"
          class="h-full space-y-6 rounded-xl border border-border bg-background p-6 text-foreground shadow-md"
        >
          <h2 class="text-lg font-bold">{{ panel.title }}</h2>
          <SwatchGrid />
          <TypeScale />
          <ComponentShowcase />
        </section>
      </div>
    </div>
  </div>
</template>
