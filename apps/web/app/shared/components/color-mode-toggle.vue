<script setup lang="ts">
import { Moon, Sun } from 'lucide-vue-next';
import { useColorMode } from '#imports';
import { Button } from '~/shared/ui/button';

const colorMode = useColorMode();

function toggleColorMode() {
  colorMode.preference = colorMode.value === 'dark' ? 'light' : 'dark';
}
</script>

<template>
  <Button
    variant="ghost"
    size="icon"
    :aria-label="colorMode.value === 'dark' ? $t('colorMode.toLight') : $t('colorMode.toDark')"
    @click="toggleColorMode"
  >
    <Sun v-if="colorMode.value === 'dark'" class="size-4" />
    <Moon v-else class="size-4" />
  </Button>
</template>
