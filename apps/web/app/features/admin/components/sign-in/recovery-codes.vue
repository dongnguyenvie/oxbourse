<script setup lang="ts">
import { Check, Copy } from 'lucide-vue-next';
import { ref } from 'vue';
import { Button } from '~/shared/ui/button';
import { Checkbox } from '~/shared/ui/checkbox';

/** Shown once after enrolment: the 10 single-use recovery codes (ACC-82). */
const props = defineProps<{ codes: string[] }>();
const emit = defineEmits<{ done: [] }>();

const saved = ref(false);
const copied = ref(false);

async function copy() {
  try {
    await navigator.clipboard.writeText(props.codes.join('\n'));
    copied.value = true;
  } catch {
    // Clipboard blocked: the codes stay on screen to copy by hand.
  }
}
</script>

<template>
  <div class="space-y-4">
    <p class="text-sm text-muted-foreground">{{ $t('admin.signIn.recoveryIntro') }}</p>
    <ul class="grid grid-cols-2 gap-2 rounded-md bg-muted p-3 font-mono text-sm">
      <li v-for="code in codes" :key="code" class="select-all">{{ code }}</li>
    </ul>
    <Button type="button" variant="outline" class="w-full" @click="copy">
      <component :is="copied ? Check : Copy" class="mr-2 size-4" />
      {{ copied ? $t('admin.signIn.copied') : $t('admin.signIn.copy') }}
    </Button>
    <label class="flex items-center gap-2 text-sm">
      <Checkbox v-model="saved" />
      {{ $t('admin.signIn.savedCodes') }}
    </label>
    <Button type="button" class="w-full" :disabled="!saved" @click="emit('done')">{{
      $t('admin.signIn.continue')
    }}</Button>
  </div>
</template>
