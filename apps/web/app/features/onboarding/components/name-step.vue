<script setup lang="ts">
import { FIRST_NAME_MAX, FIRST_NAME_PATTERN } from '@repo/core';
import type { OnboardingState } from '../composables/use-onboarding';
import { ref } from 'vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';

const props = defineProps<{ state: OnboardingState }>();

const name = ref(props.state.me.value?.firstName ?? '');
const invalid = ref(false);

async function submit() {
  const value = name.value.trim().replace(/\s+/g, ' ');
  invalid.value =
    [...value].length < 1 || [...value].length > FIRST_NAME_MAX || !FIRST_NAME_PATTERN.test(value);
  if (invalid.value) return;
  await props.state.saveBasics({ firstName: value });
}
</script>

<template>
  <form class="flex flex-col gap-3" novalidate @submit.prevent="submit">
    <Label for="onboarding-name">{{ $t('onboarding.name.label') }}</Label>
    <Input
      id="onboarding-name"
      v-model="name"
      autocomplete="given-name"
      :maxlength="FIRST_NAME_MAX"
      :placeholder="$t('onboarding.name.placeholder')"
      :aria-invalid="invalid"
      autofocus
    />
    <p
      class="text-sm"
      :class="invalid ? 'text-destructive' : 'text-muted-foreground'"
      :role="invalid ? 'alert' : undefined"
    >
      {{ invalid ? $t('onboarding.errors.INVALID_FIRST_NAME') : $t('onboarding.name.hint') }}
    </p>
    <Button type="submit" variant="primary" size="lg" :disabled="state.saving.value || !name.trim()">
      {{ $t('onboarding.continue') }}
    </Button>
  </form>
</template>
