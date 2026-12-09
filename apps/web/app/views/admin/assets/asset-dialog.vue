<script setup lang="ts">
import { computed, reactive, watch } from 'vue';
import { useAdminErrorMessage } from '~/features/admin';
import type { AdminCreateAssetInputBody } from '~/core/api/__generated__/admin/models';
import type { ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';

/** Add an asset (WAL-8): code and display name, and the ledger scale that never changes (WAL-3). */
const props = defineProps<{
  create: (body: AdminCreateAssetInputBody) => Promise<ApiFailure | null>;
  saving: boolean;
}>();
const open = defineModel<boolean>('open', { required: true });
const errorMessage = useAdminErrorMessage();

const draft = reactive({ code: '', name: '', scale: '6' });
const failure = ref<ApiFailure | null>(null);
watch(open, (now) => {
  if (!now) return;
  Object.assign(draft, { code: '', name: '', scale: '6' });
  failure.value = null;
});

const scale = computed(() => (/^\d{1,2}$/.test(draft.scale) ? Number(draft.scale) : NaN));
const valid = computed(
  () =>
    /^[A-Z0-9]{2,12}$/.test(draft.code) &&
    draft.name.trim().length > 0 &&
    scale.value >= 0 &&
    scale.value <= 36,
);

async function submit() {
  failure.value = await props.create({ code: draft.code, name: draft.name.trim(), scale: scale.value });
  if (!failure.value) open.value = false;
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.assets.addAsset') }}</DialogTitle>
        <DialogDescription>{{ $t('admin.assets.addAssetHint') }}</DialogDescription>
      </DialogHeader>
      <form class="space-y-3" @submit.prevent="valid && submit()">
        <div class="space-y-1.5">
          <Label for="asset-code">{{ $t('admin.assets.fields.code') }}</Label>
          <Input
            id="asset-code"
            v-model="draft.code"
            class="font-mono uppercase"
            maxlength="12"
            autocomplete="off"
            @input="draft.code = draft.code.toUpperCase()"
          />
        </div>
        <div class="space-y-1.5">
          <Label for="asset-name">{{ $t('admin.assets.fields.name') }}</Label>
          <Input id="asset-name" v-model="draft.name" maxlength="64" autocomplete="off" />
        </div>
        <div class="space-y-1.5">
          <Label for="asset-scale">{{ $t('admin.assets.fields.scale') }}</Label>
          <Input id="asset-scale" v-model="draft.scale" class="font-mono" inputmode="numeric" maxlength="2" />
          <p class="text-xs text-muted-foreground">{{ $t('admin.assets.fields.scaleHint') }}</p>
        </div>
        <SharedFormError :message="errorMessage(failure)" />
        <DialogFooter class="gap-2">
          <Button type="button" variant="outline" :disabled="saving" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button type="submit" :disabled="!valid || saving">{{ $t('admin.assets.addAsset') }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
