<script setup lang="ts">
import { RotateCw } from 'lucide-vue-next';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { computed } from 'vue';

// ENG-100: a failed page or refetch under rows that stay on screen; the full
// `SharedLoadError` is for an empty list.
const props = defineProps<{ failure: ApiFailure }>();

defineEmits<{ retry: [] }>();

const errorMessage = useErrorMessage();
const message = computed(() => errorMessage(props.failure));
</script>

<template>
  <p
    class="flex flex-wrap items-center justify-center gap-2 px-4 py-2 text-center text-sm text-destructive"
    role="alert"
  >
    {{ message }}
    <button
      type="button"
      class="inline-flex items-center gap-1 font-semibold underline"
      @click="$emit('retry')"
    >
      <RotateCw class="size-3.5" />
      {{ $t('common.retry') }}
    </button>
  </p>
</template>
