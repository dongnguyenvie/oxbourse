<script setup lang="ts">
import { LegalDocumentType, Locale } from '@repo/core';
import { useAdminErrorMessage, AdminConfirmDialog } from '~/features/admin';
import DocumentsTable from './documents-table.vue';
import EditorCard, { type LegalDraft } from './editor-card.vue';
import { useLegalDocuments, RECONSENT_TYPES } from '~/features/admin-legal';
import { computed, onMounted, reactive, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import { Alert, AlertDescription } from '~/shared/ui/alert';

/**
 * Legal documents (APP-8..11, ADM-31, `app_config:write`): the current
 * version per type and locale, and a Markdown editor with preview that
 * publishes a new version. Rows are never edited; publishing inserts one.
 */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { loading, publishing, failure, refresh, current, publish } = useLegalDocuments();

useHead({ title: () => t('admin.legal.title') });
onMounted(refresh);

const today = () => new Date().toISOString().slice(0, 10);

const draft = reactive<LegalDraft>({
  type: LegalDocumentType.TERMS,
  locale: Locale.EN,
  version: today(),
  content: '',
});

const triggersReconsent = computed(() => RECONSENT_TYPES.includes(draft.type));

function edit(type: LegalDocumentType, locale: Locale) {
  draft.type = type;
  draft.locale = locale;
  draft.content = current(type, locale)?.content ?? '';
  document.getElementById('legal-editor')?.scrollIntoView({ behavior: 'smooth' });
}

const confirmOpen = ref(false);

async function runPublish() {
  const failed = await publish({
    type: draft.type,
    locale: draft.locale,
    version: draft.version.trim(),
    content: draft.content,
  });
  confirmOpen.value = false;
  if (!failed) {
    pushAlert(
      t('admin.legal.published', {
        type: t(`admin.legal.type.${draft.type}`),
        version: draft.version.trim(),
      }),
      { status: 'success' },
    );
  }
}
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.legal.title') }}</h1>

    <Alert v-if="failure" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <DocumentsTable :loading="loading" :current="current" @edit="edit" />

    <EditorCard
      v-model:draft="draft"
      :publishing="publishing"
      :current="current"
      @publish="confirmOpen = true"
    />

    <AdminConfirmDialog
      v-model:open="confirmOpen"
      :title="$t('admin.legal.confirm.title')"
      :body="
        $t('admin.legal.confirm.body', {
          type: $t(`admin.legal.type.${draft.type}`),
          locale: $t(`admin.legal.locale.${draft.locale}`),
          version: draft.version.trim(),
        }) + (triggersReconsent ? ` ${$t('admin.legal.reconsentWarning')}` : '')
      "
      :confirm-label="$t('admin.legal.publish')"
      :destructive="triggersReconsent"
      :busy="publishing"
      @confirm="runPublish"
    />
  </section>
</template>
