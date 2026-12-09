<script setup lang="ts">
import { Pencil } from 'lucide-vue-next';
import type { LegalDocumentType, Locale } from '@repo/core';
import { useAdminFormat } from '~/features/admin';
import { type useLegalDocuments, LEGAL_LOCALES, LEGAL_TYPES } from '~/features/admin-legal';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

defineProps<{ loading: boolean; current: ReturnType<typeof useLegalDocuments>['current'] }>();
const emit = defineEmits<{ edit: [type: LegalDocumentType, locale: Locale] }>();
const { formatDate } = useAdminFormat();
</script>

<template>
  <Card class="py-0">
    <SharedSpinner v-if="loading" pane />
    <Table v-else>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.legal.columns.document') }}</TableHead>
          <TableHead v-for="locale in LEGAL_LOCALES" :key="locale">{{
            $t(`admin.legal.locale.${locale}`)
          }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="type in LEGAL_TYPES" :key="type">
          <TableCell class="font-medium">{{ $t(`admin.legal.type.${type}`) }}</TableCell>
          <TableCell v-for="locale in LEGAL_LOCALES" :key="locale">
            <div class="flex items-center justify-between gap-2">
              <div v-if="current(type, locale)">
                <div class="font-mono">{{ current(type, locale)!.version }}</div>
                <div class="text-xs text-muted-foreground">
                  {{ formatDate(current(type, locale)!.publishedAt) }}
                </div>
              </div>
              <span v-else class="text-muted-foreground">{{ $t('admin.legal.notPublished') }}</span>
              <Button
                variant="ghost"
                size="icon"
                :aria-label="$t('admin.legal.edit')"
                @click="emit('edit', type, locale)"
              >
                <Pencil class="size-4" />
              </Button>
            </div>
          </TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </Card>
</template>
