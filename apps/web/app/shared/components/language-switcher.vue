<script setup lang="ts">
import { Languages } from 'lucide-vue-next';
import { computed } from 'vue';
import { useLocalePreference } from '~/shared/composables/use-locale-preference';
import { Button } from '~/shared/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';

/** EN / VI switcher. The URL never changes; the choice is saved per device. */
const { locale, locales, choose } = useLocalePreference();

const current = computed(() => locales.value.find((l) => l.code === locale.value));
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger as-child>
      <Button variant="ghost" size="sm" class="gap-1.5" :aria-label="$t('language.label')">
        <Languages class="size-4" />
        <span class="uppercase">{{ current?.code }}</span>
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="w-40">
      <DropdownMenuRadioGroup :model-value="locale" @update:model-value="(code) => choose(String(code))">
        <DropdownMenuRadioItem v-for="l in locales" :key="l.code" :value="l.code">
          {{ l.name }}
        </DropdownMenuRadioItem>
      </DropdownMenuRadioGroup>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
