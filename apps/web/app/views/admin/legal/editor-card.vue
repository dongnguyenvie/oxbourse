<script setup lang="ts">
import { LegalDocumentType, Locale } from '@repo/core';
import { useAdminFormat } from '~/features/admin';
import {
  type useLegalDocuments,
  LEGAL_LOCALES,
  LEGAL_TYPES,
  RECONSENT_TYPES,
  AdminLegalMarkdownEditor,
} from '~/features/admin-legal';
import { computed } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';

export interface LegalDraft {
  type: LegalDocumentType;
  locale: Locale;
  version: string;
  content: string;
}

const draft = defineModel<LegalDraft>('draft', { required: true });
const props = defineProps<{
  publishing: boolean;
  current: ReturnType<typeof useLegalDocuments>['current'];
}>();
const emit = defineEmits<{ publish: [] }>();
const { formatDate } = useAdminFormat();

/** Same shape the API accepts (APP-8a). */
const VERSION_PATTERN = /^[A-Za-z0-9._-]{1,32}$/;

const versionInvalid = computed(() => !VERSION_PATTERN.test(draft.value.version.trim()));
const canPublish = computed(
  () => !versionInvalid.value && draft.value.content.trim().length > 0 && !props.publishing,
);
const triggersReconsent = computed(() => RECONSENT_TYPES.includes(draft.value.type));
const existing = computed(() => props.current(draft.value.type, draft.value.locale));
/** Both languages go out under one version (APP-8): suggest the other locale's newest. */
const otherLocaleVersion = computed(
  () => props.current(draft.value.type, draft.value.locale === Locale.EN ? Locale.VI : Locale.EN)?.version,
);

function startFromCurrent() {
  draft.value.content = existing.value?.content ?? '';
}
</script>

<template>
  <Card id="legal-editor">
    <CardHeader>
      <CardTitle>{{ $t('admin.legal.newVersion') }}</CardTitle>
      <CardDescription>{{ $t('admin.legal.newVersionHint') }}</CardDescription>
    </CardHeader>
    <CardContent class="space-y-4">
      <div class="grid gap-4 sm:grid-cols-3">
        <div class="space-y-2">
          <Label>{{ $t('admin.legal.columns.document') }}</Label>
          <Select v-model="draft.type">
            <SelectTrigger class="w-full" :aria-label="$t('admin.legal.columns.document')"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="type in LEGAL_TYPES" :key="type" :value="type">{{
                $t(`admin.legal.type.${type}`)
              }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="space-y-2">
          <Label>{{ $t('admin.legal.language') }}</Label>
          <Select v-model="draft.locale">
            <SelectTrigger class="w-full" :aria-label="$t('admin.legal.language')"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="locale in LEGAL_LOCALES" :key="locale" :value="locale">{{
                $t(`admin.legal.locale.${locale}`)
              }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="space-y-2">
          <Label for="legal-version">{{ $t('admin.legal.version') }}</Label>
          <Input id="legal-version" v-model="draft.version" class="font-mono" maxlength="32" />
          <SharedFormError v-if="versionInvalid" :message="$t('admin.legal.versionFormat')" />
          <p
            v-else-if="otherLocaleVersion && otherLocaleVersion !== draft.version.trim()"
            class="text-sm text-muted-foreground"
          >
            {{ $t('admin.legal.otherLocaleVersion', { version: otherLocaleVersion }) }}
          </p>
        </div>
      </div>

      <div class="flex flex-wrap items-center justify-between gap-2 text-sm text-muted-foreground">
        <span v-if="existing">{{
          $t('admin.legal.currentIs', { version: existing.version, date: formatDate(existing.publishedAt) })
        }}</span>
        <span v-else>{{ $t('admin.legal.notPublished') }}</span>
        <Button v-if="existing" variant="outline" size="sm" @click="startFromCurrent">{{
          $t('admin.legal.startFromCurrent')
        }}</Button>
      </div>

      <AdminLegalMarkdownEditor id="legal-content" v-model="draft.content" />

      <Alert v-if="triggersReconsent">
        <AlertDescription>{{ $t('admin.legal.reconsentWarning') }}</AlertDescription>
      </Alert>

      <div class="flex justify-end">
        <Button :disabled="!canPublish" @click="emit('publish')">{{ $t('admin.legal.publish') }}</Button>
      </div>
    </CardContent>
  </Card>
</template>
