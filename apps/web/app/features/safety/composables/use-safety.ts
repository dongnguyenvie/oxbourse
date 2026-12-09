import type { SafetyTarget } from '../safety-types';
import { storeToRefs } from 'pinia';
import { useSafetyStore } from '../safety-store';

/**
 * Block and report from anywhere (WEB-67..70). Callers open a dialog here;
 * `SafetyHost`, mounted once in the app layout, shows it, so the dialog and
 * its confirmation outlive the page that opened it. `blocked` lists the
 * members blocked in this tab: the lists drop them
 * at once, before any refetch (SAF-3).
 */
export function useSafety() {
  const { dialog, blocked } = storeToRefs(useSafetyStore());

  function openBlock(target: SafetyTarget) {
    dialog.value = { kind: 'block', target };
  }

  function openReport(target: SafetyTarget) {
    dialog.value = { kind: 'report', target };
  }

  function close() {
    dialog.value = null;
  }

  function markBlocked(userId: string) {
    if (!blocked.value.includes(userId)) blocked.value = [...blocked.value, userId];
  }

  return { dialog, blocked, openBlock, openReport, close, markBlocked };
}
