import { usePhoneCountries as usePhoneCountriesQuery } from '~/core/api/__generated__/member/auth/auth';
import { computed } from 'vue';

/** ACC-153: the countries the API sends SMS to, for the phone field's picker. */
export function usePhoneCountries() {
  const { data } = usePhoneCountriesQuery();
  return { countries: computed(() => data.value?.countries ?? []) };
}
