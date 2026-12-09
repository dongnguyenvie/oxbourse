import { storeToRefs } from 'pinia';
import { useAppStore } from '~/core/shell/app-store';

/** Text shown before every title, such as the unread count `(3)`; `''` for none (ENG-260). */
export function useTitlePrefix() {
  return storeToRefs(useAppStore()).titlePrefix;
}
