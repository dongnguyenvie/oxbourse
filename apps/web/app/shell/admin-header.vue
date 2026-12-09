<script setup lang="ts">
import { PanelLeft } from 'lucide-vue-next';
import { computed } from 'vue';
import { useI18n } from '#imports';
import SharedColorModeToggle from '~/shared/components/color-mode-toggle.vue';
import SharedLanguageSwitcher from '~/shared/components/language-switcher.vue';
import LayoutProfileDropdownMenu from '~/shell/profile-dropdown-menu.vue';
import { Button } from '~/shared/ui/button';

const props = defineProps<{
  /** Drives the toggle button's accessible name — the label names the action
   *  the click performs, not a generic "Toggle sidebar". */
  sidebarCollapsed: boolean;
}>();

const emit = defineEmits<{
  toggleSidebar: [];
}>();

const { t } = useI18n();

const sidebarToggleLabel = computed(() =>
  props.sidebarCollapsed ? t('admin.expandNav') : t('admin.collapseNav'),
);
</script>

<template>
  <header class="flex h-14 shrink-0 items-center justify-between border-b border-border bg-card px-4">
    <Button
      variant="ghost"
      size="icon"
      class="size-8"
      :aria-label="sidebarToggleLabel"
      :title="sidebarToggleLabel"
      @click="emit('toggleSidebar')"
    >
      <PanelLeft class="size-4" />
    </Button>

    <div class="flex items-center gap-2">
      <SharedLanguageSwitcher />
      <SharedColorModeToggle class="size-8" />
      <LayoutProfileDropdownMenu />
    </div>
  </header>
</template>
