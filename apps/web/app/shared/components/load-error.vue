<script setup lang="ts">
import { RotateCw, WifiOff } from 'lucide-vue-next';
import { Button } from '~/shared/ui/button';

// A failed request and an empty result set are different things. Saying
// "nobody new nearby" when the network dropped sends the member off to widen
// their filters instead of retrying, so failures get their own state.
defineProps<{ message?: string }>();

defineEmits<{ retry: [] }>();
</script>

<template>
  <div class="flex flex-col items-center px-6 py-16 text-center" role="alert">
    <WifiOff class="size-8 text-muted-foreground" />
    <p class="mt-3 font-semibold text-primary">{{ $t('loadError.title') }}</p>
    <p class="mt-1 max-w-sm text-sm text-muted-foreground">{{ message ?? $t('loadError.message') }}</p>
    <Button type="button" variant="outline" class="mt-5" @click="$emit('retry')">
      <RotateCw class="mr-2 size-4" />
      {{ $t('common.retry') }}
    </Button>
  </div>
</template>
