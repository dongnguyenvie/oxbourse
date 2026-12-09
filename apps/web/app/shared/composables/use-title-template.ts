import { useHead } from '#imports';
import { useTitlePrefix } from '~/shared/composables/use-title-prefix';

/**
 * ENG-260: the one `<title>` template. Pages set only their own title
 * (`useHead({ title })`); the template appends the suffix (`brand.name` from
 * `app.vue` and `error.vue`, `admin.consoleName` from the admin layout and
 * admin sign-in) and puts the unread prefix in front (`(3) Chats · Boilerplate`).
 */
export function useTitleTemplate(suffix: () => string) {
  const prefix = useTitlePrefix();
  useHead(() => {
    const tail = suffix();
    const lead = prefix.value;
    return {
      titleTemplate: (title?: string) => {
        const full = title ? `${title} · ${tail}` : tail;
        return lead ? `${lead} ${full}` : full;
      },
    };
  });
}
