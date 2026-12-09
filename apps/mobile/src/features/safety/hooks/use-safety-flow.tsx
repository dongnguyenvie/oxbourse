import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useDialog } from '@/shared/components/confirm-dialog';
import { useToast } from '@/shared/components/toast';
import { errorMessage, type Result } from '@/core/api';
import { memberBlocked } from '../blocked';
import { ReportSheet } from '../components/report-sheet';
import type { SafetyTarget } from '../types';
import { useBlockUser } from './use-block-user';

/**
 * Block confirm (`useDialog`) + report sheet for a screen. `onDone` runs once the member is blocked
 * (directly, or when the report confirmation closes) and their lists are cleaned, so the
 * screen can leave. A failed block is a toast (ENG-105) and also comes back from `askBlock`.
 * Render `element` once in the screen.
 */
export function useSafetyFlow({ onDone }: { onDone?: (target: SafetyTarget) => void } = {}) {
  const { t } = useTranslation();
  const dialog = useDialog();
  const toast = useToast();
  const { block, pending } = useBlockUser();
  const [reporting, setReporting] = useState<SafetyTarget | null>(null);

  /** SAF-1: block only after a confirm. SAF-5: nothing tells the other member. SAF-6: no unblock. */
  async function askBlock(target: SafetyTarget): Promise<Result | null> {
    const confirmed = await dialog.confirm({
      title: t('safety.block.title', { name: target.name }),
      body: t('safety.block.body'),
      confirmLabel: t('safety.block.confirm'),
      destructive: true,
    });
    if (!confirmed) return null;
    const result = await block(target);
    if (result.ok) onDone?.(target);
    else toast.show(errorMessage(t, 'safety', result.error));
    return result;
  }

  const element = (
    <ReportSheet
      target={reporting}
      onClose={() => setReporting(null)}
      onReported={(target) => {
        setReporting(null);
        memberBlocked(target);
        onDone?.(target);
      }}
    />
  );

  /** `reporting`: the report sheet is up; the server may end the match meanwhile, so the screen stays put. */
  return { askBlock, askReport: setReporting, pending, reporting: reporting !== null, element };
}
