import { Undo2 } from 'lucide-react-native';
import { Pressable } from 'react-native';
import { useTranslation } from 'react-i18next';
import { BottomSheet } from '@/shared/components/bottom-sheet';
import { useDialog } from '@/shared/components/confirm-dialog';
import { Text } from '@/shared/ui/text';
import { COLORS } from '@/shared/theme/colors';

/**
 * CHA-94: the long-press menu of my own message (still unsendable), then the
 * confirmation "Unsend this message? It will be removed for both of you."
 */
export function UnsendMenu({
  messageId,
  onClose,
  onUnsend,
}: {
  messageId: string | null;
  onClose: () => void;
  onUnsend: (messageId: string) => void;
}) {
  const { t } = useTranslation();
  const dialog = useDialog();

  async function confirmUnsend(id: string) {
    const confirmed = await dialog.confirm({
      title: t('chat.unsend.title'),
      body: t('chat.unsend.body'),
      confirmLabel: t('chat.unsend.confirm'),
      destructive: true,
    });
    if (confirmed) onUnsend(id);
  }

  return (
    <BottomSheet open={messageId !== null} onClose={onClose} className="px-4">
      <Pressable
        className="flex-row items-center gap-3 rounded-md px-3 py-4 active:bg-accent"
        onPress={() => {
          onClose();
          if (messageId) void confirmUnsend(messageId);
        }}
      >
        <Undo2 size={22} color={COLORS.danger} />
        <Text className="text-base font-semibold text-danger">{t('chat.unsend.action')}</Text>
      </Pressable>
      <Pressable className="items-center rounded-md px-3 py-4 active:bg-accent" onPress={onClose}>
        <Text className="text-base text-muted-foreground">{t('common.cancel')}</Text>
      </Pressable>
    </BottomSheet>
  );
}
