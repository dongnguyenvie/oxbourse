<script setup lang="ts">
import { Locale } from '@repo/core';
import { CAMPAIGN_SEGMENTS, type CampaignForm } from '~/features/admin-campaigns';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Button } from '~/shared/ui/button';
import { Card, CardContent } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import { Textarea } from '~/shared/ui/textarea';

/** Name, segment with live audience (MKT-8), EN / VI content tabs, CTA URL; Preview and Test send. */
defineProps<{ editable: boolean; audience: number | null; busy: boolean; complete: boolean }>();
const form = defineModel<CampaignForm>('form', { required: true });
const locale = defineModel<Locale>('locale', { required: true });
const emit = defineEmits<{ preview: []; testSend: [] }>();

const LOCALES = [Locale.EN, Locale.VI] as const;
const suffix = (value: Locale) => (value === Locale.EN ? 'En' : 'Vi');
type LocalizedField = 'subject' | 'preview' | 'body' | 'ctaLabel';
const field = (name: LocalizedField, value: Locale) => `${name}${suffix(value)}` as keyof CampaignForm;
</script>

<template>
  <Card>
    <CardContent class="space-y-4">
      <div class="grid gap-4 sm:grid-cols-2">
        <div class="space-y-1.5">
          <Label for="campaign-name">{{ $t('admin.campaigns.fields.name') }}</Label>
          <Input id="campaign-name" v-model="form.name" maxlength="120" :disabled="!editable" />
        </div>
        <div class="space-y-1.5">
          <Label>{{ $t('admin.campaigns.fields.segment') }}</Label>
          <Select v-model="form.segment" :disabled="!editable">
            <SelectTrigger class="w-full" :aria-label="$t('admin.campaigns.fields.segment')"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="value in CAMPAIGN_SEGMENTS" :key="value" :value="value">{{
                $t(`admin.campaigns.segments.${value}`)
              }}</SelectItem>
            </SelectContent>
          </Select>
          <p class="text-xs text-muted-foreground">
            {{ audience === null ? '…' : $t('admin.campaigns.audience', { count: audience }) }}
          </p>
        </div>
      </div>

      <Tabs v-model="locale">
        <TabsList>
          <TabsTrigger v-for="value in LOCALES" :key="value" :value="value">{{
            $t(`admin.campaigns.locales.${value}`)
          }}</TabsTrigger>
        </TabsList>
        <TabsContent v-for="value in LOCALES" :key="value" :value="value" class="space-y-4 pt-2">
          <div class="space-y-1.5">
            <Label :for="`subject-${value}`">{{ $t('admin.campaigns.fields.subject') }}</Label>
            <Input
              :id="`subject-${value}`"
              v-model="form[field('subject', value)]"
              maxlength="150"
              :disabled="!editable"
            />
          </div>
          <div class="space-y-1.5">
            <Label :for="`preview-${value}`">{{ $t('admin.campaigns.fields.preview') }}</Label>
            <Input
              :id="`preview-${value}`"
              v-model="form[field('preview', value)]"
              maxlength="200"
              :disabled="!editable"
            />
          </div>
          <div class="space-y-1.5">
            <Label :for="`body-${value}`">{{ $t('admin.campaigns.fields.body') }}</Label>
            <Textarea
              :id="`body-${value}`"
              v-model="form[field('body', value)]"
              rows="10"
              maxlength="5000"
              :disabled="!editable"
            />
            <p class="text-xs text-muted-foreground">{{ $t('admin.campaigns.bodyHint') }}</p>
          </div>
          <div class="space-y-1.5">
            <Label :for="`cta-${value}`">{{ $t('admin.campaigns.fields.ctaLabel') }}</Label>
            <Input
              :id="`cta-${value}`"
              v-model="form[field('ctaLabel', value)]"
              maxlength="40"
              :disabled="!editable"
            />
          </div>
        </TabsContent>
      </Tabs>

      <div class="space-y-1.5">
        <Label for="cta-url">{{ $t('admin.campaigns.fields.ctaUrl') }}</Label>
        <Input
          id="cta-url"
          v-model="form.ctaUrl"
          type="url"
          :placeholder="$t('common.urlPlaceholder')"
          maxlength="500"
          :disabled="!editable"
        />
      </div>

      <div class="flex flex-wrap gap-2 border-t pt-4">
        <Button variant="outline" :disabled="busy || !complete" @click="emit('preview')">{{
          $t('admin.campaigns.preview')
        }}</Button>
        <Button variant="outline" :disabled="busy || !complete" @click="emit('testSend')">{{
          $t('admin.campaigns.testSend')
        }}</Button>
        <SharedSpinner v-if="busy" class="self-center text-muted-foreground" />
      </div>
    </CardContent>
  </Card>
</template>
