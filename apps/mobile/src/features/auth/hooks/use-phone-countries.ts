import { usePhoneCountries as usePhoneCountriesQuery } from '@/core/api/__generated__/auth/auth';

const FALLBACK = [{ code: 'VN', dialCode: '84' }];

/** ACC-151: the countries the picker offers; `VN` until the query answers. */
export function usePhoneCountries() {
  const { data } = usePhoneCountriesQuery({ query: { staleTime: Infinity } });
  return data?.countries ?? FALLBACK;
}
