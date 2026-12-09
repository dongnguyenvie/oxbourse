<script setup lang="ts">
import { reportError } from '~/core/analytics/report-error';
import type { AdminTotpSetup } from '../../session/admin-session-types';
import { computed, ref, watch } from 'vue';
import AdminSignInCodeForm from './code-form.vue';
import { Skeleton } from '~/shared/ui/skeleton';

/** First sign-in: scan the otpauth URI (or type the secret), then confirm one code (ACC-82). */
const props = defineProps<{ setup: AdminTotpSetup; busy: boolean; error: string | null }>();
const emit = defineEmits<{ submit: [code: string]; back: [] }>();

const qr = ref<string | null>(null);
watch(
  () => props.setup.otpauthUri,
  async (uri) => {
    // Client only, loaded on demand: qrcode's Node build (pngjs) crashes the Cloudflare worker at load.
    if (!import.meta.client) return;
    const QRCode = await import('qrcode');
    qr.value = await QRCode.toDataURL(uri, { margin: 1, width: 192 }).catch((error: unknown) => {
      // The secret is shown as text too, so enrolment still works.
      reportError(error, 'admin.totpQr');
      return null;
    });
  },
  { immediate: true },
);

/** Groups of four, as authenticator apps print secrets. */
const secret = computed(() => props.setup.secret.replace(/(.{4})/g, '$1 ').trim());
</script>

<template>
  <div class="space-y-4">
    <p class="text-sm text-muted-foreground">{{ $t('admin.signIn.enrolIntro') }}</p>
    <div class="flex justify-center">
      <img
        v-if="qr"
        :src="qr"
        :alt="$t('admin.signIn.qrAlt')"
        class="size-48 rounded-md border bg-white p-1"
      />
      <Skeleton v-else class="size-48" />
    </div>
    <div class="space-y-1">
      <p class="text-xs text-muted-foreground">{{ $t('admin.signIn.secretLabel') }}</p>
      <p class="select-all break-all rounded-md bg-muted px-3 py-2 font-mono text-sm">{{ secret }}</p>
    </div>
    <AdminSignInCodeForm
      :busy="busy"
      :error="error"
      :submit-label="$t('admin.signIn.confirm')"
      @submit="emit('submit', $event)"
      @back="emit('back')"
    />
  </div>
</template>
