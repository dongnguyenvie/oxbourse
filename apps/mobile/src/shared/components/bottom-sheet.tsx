import type { ReactNode } from 'react';
import { Modal, Pressable, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { cn } from '@/shared/utils/cn';

/** A plain sheet from the bottom over a dimmed backdrop; tap outside to close. Every sheet-style modal uses it (ENG-106). */
export function BottomSheet({
  open,
  onClose,
  className,
  children,
}: {
  open: boolean;
  onClose: () => void;
  /** Classes for the sheet itself (padding, height, gap). */
  className?: string;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  return (
    <Modal visible={open} transparent animationType="slide" onRequestClose={onClose}>
      <View className="flex-1 justify-end">
        <Pressable
          className="absolute inset-0 bg-black/40"
          onPress={onClose}
          aria-label={t('common.close')}
        />
        <SafeAreaView
          edges={['bottom']}
          className={cn('rounded-t-card bg-background px-6 pb-4 pt-3', className)}
        >
          <View className="mb-3 h-1 w-10 self-center rounded-full bg-muted" />
          {children}
        </SafeAreaView>
      </View>
    </Modal>
  );
}
