import { usePathname } from 'expo-router';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { NoticeDialog } from '@/shared/components/confirm-dialog';
import { Text } from '@/shared/ui/text';
import { openLegal } from '@/features/legal';
import { errorMessage, type ApiError } from '@/core/api';
import { formatDate } from '@/shared/utils/format-date';
import { useModerationNotices } from '../hooks/use-moderation-notices';

/**
 * Moderator warnings (MOD-36..38): checked on open and on every foreground, shown one at a
 * time as a dialog that only "I understand" closes. Mount once in the root layout while the
 * member is in the main app. Hidden while the Community Guidelines page is open, then back.
 */
export function ModerationNotice() {
  const { t } = useTranslation();
  const pathname = usePathname();
  const { current, acknowledge, pending } = useModerationNotices();
  const [failed, setFailed] = useState<ApiError | null>(null);

  async function confirm() {
    if (!current || pending) return;
    setFailed(null);
    const result = await acknowledge(current.id);
    if (!result.ok) setFailed(result.error);
  }

  const open = !!current && !pathname.startsWith('/legal');

  return (
    <NoticeDialog
      open={open}
      title={t('safety.moderationNotice.title')}
      body={current ? t('safety.moderationNotice.body', { date: formatDate(current.createdAt) }) : undefined}
      actions={[
        { label: t('safety.moderationNotice.acknowledge'), onPress: () => void confirm(), disabled: pending },
        {
          label: t('safety.moderationNotice.guidelines'),
          onPress: () => openLegal('community-guidelines'),
          variant: 'link',
        },
      ]}
    >
      {failed ? <Text className="text-sm text-destructive">{errorMessage(t, 'safety', failed)}</Text> : null}
    </NoticeDialog>
  );
}
