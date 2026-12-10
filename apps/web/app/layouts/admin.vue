<script setup lang="ts">
import { onKeyStroke, useMediaQuery } from '@vueuse/core';
import { computed, ref, watch } from 'vue';
import { useHead, useI18n, useRoute } from '#imports';
import { useAppStore } from '~/core/shell/app-store';
import SharedAppAlerts from '~/shared/components/app-alerts.vue';
import { useTitleTemplate } from '~/shared/composables/use-title-template';
import LayoutAdminHeader from '~/shell/admin-header.vue';
import LayoutAdminSidebar from '~/shell/admin-sidebar.vue';

const appStore = useAppStore();
const route = useRoute();

// Scope class on <html> too, so teleported UI (dialogs, dropdowns, selects)
// rendered outside this layout tree still resolves admin tokens.
useHead({ htmlAttrs: { class: 'theme-admin' } });
const { t } = useI18n();
useTitleTemplate(() => t('admin.consoleName'));

/**
 * ADM-7b: from `md` up the sidebar sits in the page and the header toggle
 * collapses it to a rail. Below `md` it is off-canvas: closed on every page,
 * opened over the content by the same toggle, closed again by the backdrop,
 * Escape or a navigation. The breakpoint itself lives in CSS so the server
 * render already hides it on phones.
 */
const desktop = useMediaQuery('(min-width: 768px)');
const mobileOpen = ref(false);
const collapsed = computed(() => desktop.value && appStore.sidebarCollapsed);

function toggleSidebar() {
  if (desktop.value) appStore.toggleSidebar();
  else mobileOpen.value = !mobileOpen.value;
}
watch(
  () => route.fullPath,
  () => (mobileOpen.value = false),
);
watch(desktop, () => (mobileOpen.value = false));
onKeyStroke('Escape', () => (mobileOpen.value = false));
</script>

<template>
  <div class="theme-admin flex h-screen overflow-hidden bg-background">
    <div
      v-if="mobileOpen"
      class="fixed inset-0 z-(--z-overlay) bg-black/40 md:hidden"
      aria-hidden="true"
      @click="mobileOpen = false"
    />
    <LayoutAdminSidebar
      :collapsed="collapsed"
      class="fixed inset-y-0 left-0 z-(--z-overlay) shadow-lg md:static md:z-auto md:translate-x-0 md:shadow-none"
      :class="mobileOpen ? 'translate-x-0' : '-translate-x-full'"
    />

    <div class="flex min-w-0 flex-1 flex-col">
      <LayoutAdminHeader
        :sidebar-collapsed="desktop ? appStore.sidebarCollapsed : !mobileOpen"
        @toggle-sidebar="toggleSidebar"
      />
      <main class="flex-1 overflow-auto bg-background">
        <div class="page-container pt-6 pb-[calc(2rem+env(safe-area-inset-bottom))]">
          <slot />
        </div>
      </main>
    </div>
  </div>
  <SharedAppAlerts />
</template>
