<script setup lang="ts">
import { ErrorCode } from '@repo/core';
import { ROUTES } from '~/core/navigation/routes';
import { AppealStatus } from '@repo/core';
import { usePendingAppeal } from '~/features/auth';
import { useSessionStore } from '~/core/session/session-store';
import AppealForm from './appeal-form.vue';
import { computed, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';

/** Sanction reason keys with a label (admin's SANCTION_REASONS); anything else reads "Other". */
const REASONS = [
  'fake_profile',
  'harassment',
  'inappropriate_messages',
  'inappropriate_photos',
  'offline_behavior',
  'spam_scam',
  'underage',
  'other',
];

const { t } = useI18n();
const fmt = useFormat();
const pendingAppeal = usePendingAppeal();
const session = useSessionStore();
useHead({ title: () => t('auth.appeal.pageTitle') });

const sent = ref(false);

const suspended = computed(() => pendingAppeal.value?.code === ErrorCode.ACCOUNT_SUSPENDED);
const until = computed(() => fmt.date(pendingAppeal.value?.until, 'long'));
const reason = computed(() => {
  const key = pendingAppeal.value?.reasonCategory;
  return key && REASONS.includes(key) ? key : 'other';
});
const canAppeal = computed(
  () =>
    pendingAppeal.value?.appealStatus === AppealStatus.NONE &&
    !!pendingAppeal.value.appealToken &&
    !sent.value,
);
const statusKey = computed(() => {
  if (sent.value) return 'auth.appeal.sent';
  switch (pendingAppeal.value?.appealStatus) {
    case AppealStatus.PENDING:
      return 'auth.appeal.pending';
    case AppealStatus.UPHELD:
      return 'auth.appeal.upheld';
    case AppealStatus.NONE:
    case AppealStatus.OVERTURNED:
      return null;
    default:
      return 'auth.appeal.unavailable';
  }
});

function onSent() {
  sent.value = true;
  // The token is burned either way; drop it so a reload cannot resend.
  if (pendingAppeal.value)
    pendingAppeal.value = { ...pendingAppeal.value, appealToken: null, appealStatus: AppealStatus.PENDING };
}
</script>

<template>
  <Card class="w-full max-w-md">
    <template v-if="pendingAppeal">
      <CardHeader class="text-center">
        <CardTitle class="font-display text-26 leading-tight font-bold">
          {{ suspended ? $t('auth.appeal.suspendedTitle', { date: until }) : $t('auth.appeal.title') }}
        </CardTitle>
        <CardDescription>
          {{ $t('auth.appeal.reason', { reason: $t(`auth.appeal.reasons.${reason}`) }) }}
        </CardDescription>
        <NuxtLink
          :to="ROUTES.public.communityGuidelines"
          target="_blank"
          class="text-sm font-semibold text-primary underline"
        >
          {{ $t('auth.appeal.guidelines') }}
        </NuxtLink>
      </CardHeader>
      <CardContent class="flex flex-col gap-3">
        <p v-if="statusKey" class="text-center text-sm" role="status">{{ $t(statusKey) }}</p>
        <NuxtLink
          v-if="!sent && statusKey === 'auth.appeal.unavailable'"
          :to="ROUTES.public.support"
          class="text-center text-sm font-semibold text-primary underline"
        >
          {{ $t('auth.appeal.contactSupport') }}
        </NuxtLink>

        <AppealForm v-if="canAppeal" :appeal-token="pendingAppeal.appealToken!" @sent="onSent" />

        <Button as-child variant="outline">
          <NuxtLink :to="ROUTES.auth.signIn" @click="pendingAppeal = null">{{
            $t('auth.appeal.close')
          }}</NuxtLink>
        </Button>
      </CardContent>
    </template>

    <!-- WEB-12h: a signed-in member is in good standing (a ban ends the session). -->
    <template v-else-if="session.status === 'signedIn'">
      <CardHeader class="text-center">
        <CardTitle class="font-display text-26 leading-tight font-bold">{{
          $t('auth.appeal.nothingTitle')
        }}</CardTitle>
        <CardDescription>{{ $t('auth.appeal.nothingBody') }}</CardDescription>
      </CardHeader>
      <CardContent class="flex flex-col">
        <Button as-child variant="primary" size="lg">
          <NuxtLink :to="ROUTES.app.home">{{ $t('auth.openApp') }}</NuxtLink>
        </Button>
      </CardContent>
    </template>

    <template v-else>
      <CardHeader class="text-center">
        <CardTitle class="font-display text-26 leading-tight font-bold">{{
          $t('auth.appeal.pageTitle')
        }}</CardTitle>
        <CardDescription>{{ $t('auth.appeal.signInFirst') }}</CardDescription>
      </CardHeader>
      <CardContent class="flex flex-col">
        <Button as-child variant="primary" size="lg">
          <NuxtLink :to="ROUTES.auth.signIn">{{ $t('auth.appeal.signIn') }}</NuxtLink>
        </Button>
      </CardContent>
    </template>
  </Card>
</template>
