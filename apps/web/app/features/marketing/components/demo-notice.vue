<script setup lang="ts">
/**
 * Landing-page notice for demo deployments: not a live service, where to read the sign-in code
 * (OTP mail goes to a catch-all inbox) and who to contact. Renders nothing unless configured.
 */
import { FlaskConical } from 'lucide-vue-next';
import { useDemoNotice } from '../composables/use-demo-notice';

const demo = useDemoNotice();
</script>

<template>
  <div
    v-if="demo"
    role="note"
    class="flex items-start gap-3 rounded-lg border border-border bg-secondary px-4 py-3 text-left text-sm text-foreground"
  >
    <FlaskConical class="mt-0.5 size-4.5 shrink-0 text-brand" aria-hidden="true" />
    <div class="space-y-1">
      <p>
        <span class="font-bold">{{ $t('marketing.demo.label') }}</span>
        {{ ' ' }}{{ $t('marketing.demo.notLive') }}
      </p>
      <i18n-t v-if="demo.inboxUrl" keypath="marketing.demo.inbox" tag="p">
        <template #inbox>
          <a
            :href="demo.inboxUrl"
            target="_blank"
            rel="noopener"
            class="font-semibold text-brand underline"
            >{{ demo.inboxUrl.replace(/^https?:\/\//, '') }}</a
          >
        </template>
      </i18n-t>
      <i18n-t v-if="demo.name || demo.email" keypath="marketing.demo.contact" tag="p">
        <template #contact>
          <span class="font-semibold">{{ demo.name }}</span>
          <!-- Wrapped so the closing ")" is not followed by template whitespace before the sentence's full stop. -->
          <span v-if="demo.email"
            >{{ ' ' }}(<a :href="`mailto:${demo.email}`" class="font-semibold text-brand underline">{{
              demo.email
            }}</a
            >)</span
          >
        </template>
      </i18n-t>
    </div>
  </div>
</template>
