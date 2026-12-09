<script setup lang="ts">
import { DevicePlatform, SUPPORT_MESSAGE, SUPPORT_SCREENSHOT_MAX_BYTES, SupportCategory } from '@repo/core';
import { useMounted } from '@vueuse/core';
import { CheckCircle2, ImagePlus, X } from 'lucide-vue-next';
import { AnalyticsEvent, track } from '~/core/analytics/analytics';
import { apiFailure, WebErrorCode, type ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useSessionStore } from '~/core/session/session-store';
import { submitSupportRequest, uploadSupportScreenshot } from '../support-api';
import { computed, onBeforeUnmount, ref } from 'vue';
import { useI18n } from '#imports';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Textarea } from '~/shared/ui/textarea';

// APP-20b: what the API takes for SUPPORT_SCREENSHOT (HEIC is left out: browsers cannot preview it).
const SCREENSHOT_TYPES = ['image/jpeg', 'image/png', 'image/webp'];

const { locale } = useI18n();
const session = useSessionStore();

// Same set as the app (APP-15, APP-17); the order puts safety first (APP-20).
const categories = [
  SupportCategory.SAFETY,
  SupportCategory.ACCOUNT,
  SupportCategory.BILLING,
  SupportCategory.BUG,
  SupportCategory.FEEDBACK,
  SupportCategory.OTHER,
] as const;

const email = ref('');
const category = ref<SupportCategory | ''>('');
const message = ref('');
const submitting = ref(false);
const submitted = ref(false);
const failure = ref<ApiFailure | null>(null);
const errorMessage = useErrorMessage('support.form');
const touched = ref(false);
const screenshot = ref<File | null>(null);
const screenshotPreview = ref<string | null>(null);
const screenshotInput = ref<HTMLInputElement | null>(null);

// The server never knows the session: render signed out until mounted so hydration matches (WEB-12h).
const mounted = useMounted();
const signedIn = computed(() => mounted.value && session.status === 'signedIn');

const emailInvalid = computed(
  () => !signedIn.value && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.value.trim()),
);
const categoryInvalid = computed(() => category.value === '');
const messageInvalid = computed(
  () => message.value.trim().length < SUPPORT_MESSAGE.min || message.value.length > SUPPORT_MESSAGE.max,
);
const invalid = computed(() => emailInvalid.value || categoryInvalid.value || messageInvalid.value);

/** APP-20b: one image from the file input or a paste; replaces the previous one. */
function setScreenshot(file: File | null) {
  if (screenshotPreview.value) URL.revokeObjectURL(screenshotPreview.value);
  screenshot.value = null;
  screenshotPreview.value = null;
  if (!file) return;
  if (!SCREENSHOT_TYPES.includes(file.type)) {
    failure.value = apiFailure(WebErrorCode.SCREENSHOT_TYPE);
    return;
  }
  if (file.size > SUPPORT_SCREENSHOT_MAX_BYTES) {
    failure.value = apiFailure(WebErrorCode.SCREENSHOT_TOO_LARGE);
    return;
  }
  failure.value = null;
  screenshot.value = file;
  screenshotPreview.value = URL.createObjectURL(file);
}

function onScreenshotPicked(event: Event) {
  const input = event.target as HTMLInputElement;
  setScreenshot(input.files?.[0] ?? null);
  input.value = '';
}

function onPaste(event: ClipboardEvent) {
  if (!signedIn.value) return;
  const file = [...(event.clipboardData?.files ?? [])].find((f) => f.type.startsWith('image/'));
  if (!file) return;
  event.preventDefault();
  setScreenshot(file);
}

onBeforeUnmount(() => setScreenshot(null));

async function submit() {
  touched.value = true;
  failure.value = null;
  const chosen = category.value;
  if (invalid.value || !chosen || submitting.value) return;

  submitting.value = true;
  try {
    let attachmentFileId: string | undefined;
    if (signedIn.value && screenshot.value) {
      const upload = await uploadSupportScreenshot(screenshot.value);
      if (upload.failure) {
        failure.value = upload.failure;
        return;
      }
      attachmentFileId = upload.data;
    }
    failure.value = await submitSupportRequest({
      category: chosen,
      message: message.value.trim(),
      email: signedIn.value ? undefined : email.value.trim(),
      locale: locale.value === 'vi' ? 'vi' : 'en',
      platform: DevicePlatform.WEB,
      attachmentFileId,
    });
    if (failure.value) return;
    submitted.value = true;
    setScreenshot(null);
    track(AnalyticsEvent.SUPPORT_SUBMITTED, { category: category.value });
  } finally {
    submitting.value = false;
  }
}

function reset() {
  message.value = '';
  category.value = '';
  touched.value = false;
  submitted.value = false;
}
</script>

<template>
  <div v-if="submitted" class="flex flex-col items-center py-8 text-center" role="status">
    <span class="flex size-14 items-center justify-center rounded-full bg-success/10 text-success">
      <CheckCircle2 class="size-7" />
    </span>
    <h2 class="mt-4 text-lg font-bold text-foreground">{{ $t('support.success.title') }}</h2>
    <p class="mt-1 max-w-sm text-sm text-muted-foreground">
      {{
        signedIn ? $t('support.success.bodySignedIn') : $t('support.success.body', { email: email.trim() })
      }}
    </p>
    <Button variant="outline" class="mt-6 rounded-full" @click="reset">{{
      $t('support.success.another')
    }}</Button>
  </div>

  <form v-else class="space-y-5" novalidate @submit.prevent="submit" @paste="onPaste">
    <div v-if="!signedIn" class="space-y-2">
      <Label for="support-email">{{ $t('support.form.email') }}</Label>
      <Input
        id="support-email"
        v-model="email"
        type="email"
        autocomplete="email"
        :placeholder="$t('support.form.emailPlaceholder')"
        :aria-invalid="touched && emailInvalid"
      />
      <SharedFormError v-if="touched && emailInvalid" :message="$t('support.form.validation.email')" />
    </div>

    <div class="space-y-2">
      <Label for="support-category">{{ $t('support.form.category') }}</Label>
      <Select v-model="category">
        <SelectTrigger id="support-category" class="w-full" :aria-invalid="touched && categoryInvalid">
          <SelectValue :placeholder="$t('support.form.categoryPlaceholder')" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem v-for="c in categories" :key="c" :value="c">{{
            $t(`support.categories.${c}`)
          }}</SelectItem>
        </SelectContent>
      </Select>
      <SharedFormError v-if="touched && categoryInvalid" :message="$t('support.form.validation.category')" />
      <p v-if="category === SupportCategory.SAFETY" class="text-sm text-muted-foreground">
        {{ $t('support.form.safetyHint') }}
      </p>
    </div>

    <div class="space-y-2">
      <Label for="support-message">{{ $t('support.form.message') }}</Label>
      <Textarea
        id="support-message"
        v-model="message"
        :maxlength="SUPPORT_MESSAGE.max"
        class="min-h-36"
        :placeholder="$t('support.form.messagePlaceholder')"
        :aria-invalid="touched && messageInvalid"
      />
      <div class="flex justify-between gap-4 text-sm">
        <SharedFormError
          v-if="touched && messageInvalid"
          :message="$t('support.form.validation.message', { min: SUPPORT_MESSAGE.min })"
        />
        <span v-else />
        <span class="text-muted-foreground">{{ message.length }} / {{ SUPPORT_MESSAGE.max }}</span>
      </div>
    </div>

    <div v-if="signedIn" class="space-y-2">
      <Label for="support-screenshot">{{ $t('support.form.screenshot.label') }}</Label>
      <input
        id="support-screenshot"
        ref="screenshotInput"
        type="file"
        class="sr-only"
        :accept="SCREENSHOT_TYPES.join(',')"
        @change="onScreenshotPicked"
      />
      <div v-if="screenshotPreview" class="relative w-fit">
        <img
          :src="screenshotPreview"
          :alt="$t('support.form.screenshot.label')"
          class="h-40 rounded-lg border object-cover"
        />
        <button
          type="button"
          class="absolute -top-2 -right-2 flex size-6 items-center justify-center rounded-full bg-foreground text-background"
          :aria-label="$t('support.form.screenshot.remove')"
          @click="setScreenshot(null)"
        >
          <X class="size-3.5" />
        </button>
      </div>
      <Button v-else type="button" variant="outline" class="rounded-full" @click="screenshotInput?.click()">
        <ImagePlus class="size-4" />
        {{ $t('support.form.screenshot.add') }}
      </Button>
      <p class="text-sm text-muted-foreground">{{ $t('support.form.screenshot.hint') }}</p>
    </div>

    <SharedFormError v-if="failure" :message="errorMessage(failure)" />

    <Button type="submit" class="rounded-full px-8" :disabled="submitting">
      {{ submitting ? $t('support.form.sending') : $t('support.form.submit') }}
    </Button>
  </form>
</template>
