<script setup lang="ts">
import { computed, ref } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';

/** Step 1 of admin sign-in: email + password (ACC-81). */
defineProps<{ busy: boolean; error: string | null }>();
const emit = defineEmits<{ submit: [email: string, password: string] }>();

const email = ref('');
const password = ref('');
const canSubmit = computed(() => email.value.trim().length > 0 && password.value.length > 0);

function submit() {
  if (canSubmit.value) emit('submit', email.value.trim(), password.value);
}
</script>

<template>
  <form class="space-y-4" @submit.prevent="submit">
    <div class="space-y-1.5">
      <Label for="admin-email">{{ $t('admin.signIn.email') }}</Label>
      <Input
        id="admin-email"
        v-model="email"
        type="email"
        autocomplete="username"
        required
        :disabled="busy"
      />
    </div>
    <div class="space-y-1.5">
      <Label for="admin-password">{{ $t('admin.signIn.password') }}</Label>
      <Input
        id="admin-password"
        v-model="password"
        type="password"
        autocomplete="current-password"
        required
        :disabled="busy"
      />
    </div>
    <SharedFormError :message="error" />
    <Button type="submit" class="w-full" :disabled="busy || !canSubmit">{{
      $t('admin.signIn.continue')
    }}</Button>
  </form>
</template>
