<script setup lang="ts">
import { useSession } from '~/core/session/composables/use-session';
import { ROUTES } from '~/core/navigation/routes';
import { nextMemberRoute, useAuthFailureMessage, usePendingRestore, AuthCard } from '~/features/auth';
import { fetchFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';
import { computed, onMounted, ref } from 'vue';
import { navigateTo, useHead, useI18n } from '#imports';
import SharedFormError from '~/shared/components/form-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';

const { t } = useI18n();
const fmt = useFormat();
useHead({ title: () => t('auth.restore.title') });

const pendingRestore = usePendingRestore();
const { signIn } = useSession();
const pending = ref(false);
const failure = ref<ApiFailure | null>(null);
const message = useAuthFailureMessage(failure);

const purgeDate = computed(() => fmt.date(pendingRestore.value?.purgeAt, 'long'));

onMounted(() => {
  if (!pendingRestore.value) void navigateTo(ROUTES.auth.signIn, { replace: true });
});

async function restore() {
  const restoreToken = pendingRestore.value?.restoreToken;
  if (!restoreToken) return;
  pending.value = true;
  failure.value = null;
  try {
    await signIn('restore', { restoreToken });
  } catch (error) {
    failure.value = fetchFailure(error);
    return;
  } finally {
    pending.value = false;
  }
  const redirect = pendingRestore.value?.redirect ?? null;
  pendingRestore.value = null;
  const store = useSessionStore();
  await navigateTo(
    nextMemberRoute({ memberStatus: store.memberStatus ?? '', needsConsent: store.needsConsent }, redirect),
    { replace: true },
  );
}

async function notNow() {
  pendingRestore.value = null;
  await navigateTo(ROUTES.auth.signIn, { replace: true });
}
</script>

<template>
  <AuthCard
    :title="$t('auth.restore.title')"
    :subtitle="
      pendingRestore?.restoreToken
        ? $t('auth.restore.body', { date: purgeDate })
        : $t('auth.restore.unavailable')
    "
  >
    <div class="flex flex-col gap-3">
      <SharedFormError :message="message" />
      <Button
        v-if="pendingRestore?.restoreToken"
        variant="primary"
        size="lg"
        class="w-full"
        :disabled="pending"
        @click="restore"
      >
        {{ pending ? $t('auth.restore.restoring') : $t('auth.restore.restore') }}
      </Button>
      <Button variant="outline" class="w-full" :disabled="pending" @click="notNow">
        {{ $t('auth.restore.notNow') }}
      </Button>
    </div>
  </AuthCard>
</template>
