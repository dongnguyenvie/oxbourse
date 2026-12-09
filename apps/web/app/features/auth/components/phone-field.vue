<script setup lang="ts">
import { usePhoneCountries } from '../composables/use-phone-countries';
import { watch } from 'vue';
import { Input } from '~/shared/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';

/** ACC-153: country picker (allowed countries only) next to the national-number input. */
const props = defineProps<{ id: string; invalid?: boolean; describedby?: string; placeholder?: string }>();
const phone = defineModel<string>('phone', { required: true });
const country = defineModel<string>('country', { required: true });

const { countries } = usePhoneCountries();

watch(
  countries,
  (list) => {
    if (list.length && !list.some((item) => item.code === country.value)) country.value = list[0]!.code;
  },
  { immediate: true },
);
</script>

<template>
  <div class="flex items-center gap-2">
    <Select v-model="country" :disabled="countries.length < 2">
      <SelectTrigger
        :aria-label="$t('auth.phone.country')"
        class="shrink-0 px-3 data-[size=default]:h-(--control-h-lg)"
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem v-for="item in countries" :key="item.code" :value="item.code"
          >{{ item.code }} +{{ item.dialCode }}</SelectItem
        >
      </SelectContent>
    </Select>
    <Input
      :id="props.id"
      v-model="phone"
      type="tel"
      inputmode="tel"
      autocomplete="tel-national"
      :placeholder="props.placeholder ?? $t('auth.phone.placeholder')"
      :aria-invalid="props.invalid"
      :aria-describedby="props.describedby"
      class="flex-1"
    />
  </div>
</template>
