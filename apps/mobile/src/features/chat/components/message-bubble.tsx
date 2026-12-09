import { Image } from 'expo-image';
import { RotateCw } from 'lucide-react-native';
import { ActivityIndicator, Pressable, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { MessageKind } from '@repo/core';
import { GradientFill } from '@/shared/ui/gradient';
import { Text } from '@/shared/ui/text';

import { dayLabel } from '../format';
import type { ChatItem } from '../hooks/use-conversation';
import { COLORS } from '@/shared/theme/colors';

const PHOTO_SIZE = 220;
const LONG_PRESS_MS = 350;

export function DaySeparator({ iso }: { iso: string }) {
  const { t } = useTranslation();
  return (
    <View className="items-center py-3">
      <Text className="overflow-hidden rounded-full bg-muted px-2.5 py-1 text-[11px] font-bold text-muted-foreground">
        {dayLabel(iso, t)}
      </Text>
    </View>
  );
}

/**
 * One message. Mine on the right in brand colour, theirs on the left. A pending send is
 * dimmed; a failed one offers a tap to retry; "Seen" sits under my newest read message.
 * Text or photo; an unsent message is an italic placeholder (CHA-91).
 * `onLongPress` opens the unsend menu (CHA-94), given only for my unsendable messages.
 */
export function MessageBubble({
  item,
  seen,
  onRetry,
  onOpenPhoto,
  onLongPress,
}: {
  item: ChatItem;
  seen: boolean;
  onRetry: () => void;
  onOpenPhoto: (url: string) => void;
  onLongPress?: () => void;
}) {
  const { t } = useTranslation();
  const failed = item.state === 'failed';
  const waiting = item.state === 'pending' || item.state === 'sending';
  const align = item.mine ? 'items-end' : 'items-start';

  const body = item.unsent ? (
    <View className="max-w-[76%] rounded-[20px] border border-border px-3.5 py-2.5">
      <Text className="text-base italic text-muted-foreground">{t('chat.unsent')}</Text>
    </View>
  ) : item.kind === MessageKind.PHOTO && item.photoUrl ? (
    <Pressable
      onPress={() => item.photoUrl && onOpenPhoto(item.photoUrl)}
      onLongPress={onLongPress}
      delayLongPress={LONG_PRESS_MS}
      disabled={waiting}
      aria-label={t('chat.openPhoto')}
    >
      <Image
        source={{ uri: item.photoUrl }}
        style={{ width: PHOTO_SIZE, height: PHOTO_SIZE, borderRadius: 18, opacity: waiting ? 0.6 : 1 }}
        contentFit="cover"
        transition={150}
      />
      {waiting && item.uploadProgress != null ? (
        <View
          className="absolute inset-x-4 bottom-4 h-1.5 overflow-hidden rounded-full bg-white/40"
          aria-label={t('chat.uploadingPhoto', { percent: Math.round(item.uploadProgress * 100) })}
        >
          <View
            className="h-full rounded-full bg-white"
            style={{ width: `${Math.round(item.uploadProgress * 100)}%` }}
          />
        </View>
      ) : waiting ? (
        <View className="absolute inset-0 items-center justify-center">
          <ActivityIndicator color={COLORS.white} />
        </View>
      ) : null}
    </Pressable>
  ) : (
    <Pressable
      className={`max-w-[76%] overflow-hidden rounded-[20px] px-3.5 py-2.5 ${item.mine ? 'rounded-br-md' : 'rounded-bl-md border border-border bg-card'} ${waiting ? 'opacity-60' : ''}`}
      onLongPress={onLongPress}
      delayLongPress={LONG_PRESS_MS}
      disabled={!onLongPress}
    >
      {item.mine ? <GradientFill kind="plum" style={{ borderRadius: 0 }} /> : null}
      <Text className={`text-[15px] leading-5 ${item.mine ? 'text-white' : 'text-foreground'}`}>
        {item.text}
      </Text>
    </Pressable>
  );

  return (
    <View className={`px-3.5 py-1 ${align}`}>
      {failed ? (
        <Pressable className={`gap-1 ${align}`} onPress={onRetry} aria-label={t('common.retry')}>
          {body}
          <View className="flex-row items-center gap-1">
            <RotateCw size={12} color={COLORS.danger} />
            <Text className="text-xs text-danger">{t('chat.failed')}</Text>
          </View>
        </Pressable>
      ) : (
        body
      )}
      {!failed && (seen || item.state === 'sending') ? (
        <Text className="mt-0.5 text-[11px] text-muted-foreground">
          {seen ? t('chat.seen') : t('chat.sending')}
        </Text>
      ) : null}
    </View>
  );
}
