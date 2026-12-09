<script setup lang="ts">
import { AUDIT_ACTIONS, useAuditActionLabel, type AuditLogFilters } from '~/features/admin-audit';
import { computed } from 'vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';

const filters = defineModel<AuditLogFilters>('filters', { required: true });
const emit = defineEmits<{ search: []; clear: [] }>();

const actionLabel = useAuditActionLabel();

const ALL = 'all';
const action = computed({
  get: () => filters.value.action ?? ALL,
  set: (value: string) => (filters.value.action = value === ALL ? null : value),
});
</script>

<template>
  <form class="flex flex-wrap items-end gap-3" @submit.prevent="emit('search')">
    <div class="grid gap-1">
      <Label for="audit-actor" class="text-xs text-muted-foreground">{{
        $t('admin.audit.columns.actor')
      }}</Label>
      <Input
        id="audit-actor"
        v-model="filters.actorId"
        class="w-64"
        :placeholder="$t('admin.audit.idPlaceholder')"
      />
    </div>
    <div class="grid gap-1">
      <Label for="audit-target" class="text-xs text-muted-foreground">{{
        $t('admin.audit.columns.target')
      }}</Label>
      <Input
        id="audit-target"
        v-model="filters.targetUserId"
        class="w-64"
        :placeholder="$t('admin.audit.idPlaceholder')"
      />
    </div>
    <div class="grid gap-1">
      <Label class="text-xs text-muted-foreground">{{ $t('admin.audit.columns.action') }}</Label>
      <Select v-model="action">
        <SelectTrigger class="w-56" :aria-label="$t('admin.audit.columns.action')"
          ><SelectValue
        /></SelectTrigger>
        <SelectContent>
          <SelectItem :value="ALL">{{ $t('admin.audit.allActions') }}</SelectItem>
          <SelectItem v-for="key in AUDIT_ACTIONS" :key="key" :value="key">{{ actionLabel(key) }}</SelectItem>
        </SelectContent>
      </Select>
    </div>
    <div class="grid gap-1">
      <Label for="audit-from" class="text-xs text-muted-foreground">{{ $t('admin.audit.from') }}</Label>
      <Input id="audit-from" v-model="filters.from" type="date" class="w-40" />
    </div>
    <div class="grid gap-1">
      <Label for="audit-to" class="text-xs text-muted-foreground">{{ $t('admin.audit.to') }}</Label>
      <Input id="audit-to" v-model="filters.to" type="date" class="w-40" />
    </div>
    <Button type="submit">{{ $t('admin.audit.apply') }}</Button>
    <Button type="button" variant="ghost" @click="emit('clear')">{{ $t('admin.audit.clear') }}</Button>
  </form>
</template>
