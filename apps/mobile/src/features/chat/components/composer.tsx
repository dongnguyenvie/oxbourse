import { MESSAGE_LIMITS } from '@repo/core';
import { ImagePlus, SendHorizontal } from 'lucide-react-native';
import { useState } from 'react';
import { Pressable, TextInput, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { GradientFill } from '@/shared/ui/gradient';
import { COLORS } from '@/shared/theme/colors';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

/** Text field with photo and send buttons (CHA-5, CHA-6). */
export function Composer({
  onSend,
  onPhoto,
  onTyping,
}: {
  onSend: (text: string) => void;
  onPhoto: () => void;
  onTyping: (text: string) => void;
}) {
  const { t } = useTranslation();
  const palette = useThemeColors();
  const [text, setText] = useState('');
  const trimmed = text.trim();

  const send = () => {
    if (!trimmed) return;
    onSend(trimmed);
    setText('');
  };

  return (
    <View className="flex-row items-end gap-2 border-t border-border bg-card px-3 py-2.5">
      <View className="flex-1 flex-row items-end gap-2">
        <>
          <Pressable
            className="size-[42px] items-center justify-center rounded-full border border-border bg-card"
            onPress={onPhoto}
            hitSlop={4}
            aria-label={t('chat.sendPhoto')}
          >
            <ImagePlus size={20} color={palette.ink2} />
          </Pressable>
          <TextInput
            className="max-h-32 min-h-[42px] flex-1 rounded-[21px] border border-border bg-muted px-3.5 py-2.5 font-sans text-sm text-foreground"
            placeholder={t('chat.placeholder')}
            placeholderTextColor={palette.muted}
            value={text}
            onChangeText={(next) => {
              setText(next);
              onTyping(next);
            }}
            maxLength={MESSAGE_LIMITS.textMax}
            multiline
          />
        </>
      </View>
      <Pressable
        className={`size-[42px] items-center justify-center overflow-hidden rounded-full ${trimmed ? '' : 'opacity-40'}`}
        onPress={send}
        disabled={!trimmed}
        aria-label={t('chat.send')}
      >
        <GradientFill />
        <SendHorizontal size={18} color={COLORS.white} />
      </Pressable>
    </View>
  );
}
