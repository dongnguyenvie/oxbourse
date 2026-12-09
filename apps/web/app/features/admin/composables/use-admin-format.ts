import { computed } from 'vue';
import { useI18n } from '#imports';
import { useFormat } from '~/shared/composables/use-format';

/** Dates, enum labels and language names in the console, in the admin's UI language. `—` for a missing value. */
export function useAdminFormat() {
  const { t, te, locale } = useI18n();
  const fmt = useFormat();
  const languages = computed(() => new Intl.DisplayNames([locale.value], { type: 'language' }));

  return {
    formatDateTime: (value: string | null | undefined) => fmt.dateTime(value) || '—',
    formatDate: (value: string | null | undefined) => fmt.date(value) || '—',
    /** QA-13: `<prefix>.<value>` when the key exists, else the raw value (a value the console does not know yet). */
    formatEnum: (prefix: string, value: string | null | undefined) => {
      if (!value) return '—';
      return te(`${prefix}.${value}`) ? t(`${prefix}.${value}`) : value;
    },
    /** A language code (`en`, `VI`) as its name, e.g. "English". */
    formatLanguage: (code: string | null | undefined) => {
      if (!code) return '—';
      try {
        return languages.value.of(code.toLowerCase()) ?? code;
      } catch {
        // Not a valid BCP 47 tag: show the stored code as it is.
        return code;
      }
    },
  };
}
