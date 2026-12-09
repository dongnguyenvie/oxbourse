import { useIsFocused, useRouter } from 'expo-router';
import { ChevronLeft, EllipsisVertical, RefreshCw } from 'lucide-react-native';
import { useEffect, useState } from 'react';
import { ActivityIndicator, FlatList, Pressable, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { ReportContext } from '@repo/core';
import { KeyboardView } from '@/shared/components/keyboard-view';
import { Avatar } from '@/shared/ui/avatar';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { closeConversation } from '../conversations-store';
import { Composer } from '../components/composer';
import { DaySeparator, MessageBubble } from '../components/message-bubble';
import { ImageViewer } from '../components/image-viewer';
import { pickChatPhoto } from '../photo';
import { TypingDots } from '../components/typing-dots';
import { UnsendMenu } from '../components/unsend-menu';
import { useConversation, type ChatItem } from '../hooks/use-conversation';
import { useToast } from '@/shared/components/toast';
import { SafetyMenu, useSafetyFlow } from '@/features/safety';
import { errorMessage, type Result } from '@/core/api';
import { routes } from '@/core/navigation/routes';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

function sameDay(a: string, b: string) {
  return new Date(a).toDateString() === new Date(b).toDateString();
}

/** CHA-94: my own sent message, not unsent yet, still inside its 15 minutes. */
function canUnsend(item: ChatItem) {
  return (
    item.mine &&
    !!item.id &&
    !item.unsent &&
    !!item.unsendableUntil &&
    Date.now() < Date.parse(item.unsendableUntil)
  );
}

/**
 * One conversation (CHA-5..19): newest at the bottom, older pages on scroll up, text and photo
 * messages, unsend on long press (CHA-94), typing and "Seen". A closed conversation (CHA-24..29)
 * leaves silently. The header menu reports or blocks the other member (SAF-1, SAF-9).
 */
export function ConversationScreen({ conversationId }: { conversationId: string }) {
  const { t } = useTranslation();
  const router = useRouter();
  const colors = useThemeColors();
  const toast = useToast();
  /** `NOT_FOUND` is the closed conversation: `chat.closed` leaves, there is nothing to say. */
  const showSendResult = (result: Result) => {
    if (!result.ok && result.error.code !== 'NOT_FOUND') toast.show(errorMessage(t, 'chat', result.error));
  };
  const chat = useConversation(conversationId);
  const [photo, setPhoto] = useState<string | null>(null);
  const [menu, setMenu] = useState(false);
  const [unsendId, setUnsendId] = useState<string | null>(null);
  const focused = useIsFocused();

  const leave = () => (router.canGoBack() ? router.back() : router.replace(routes.chats));
  // Blocking closes the conversation, which leaves through the effect below.
  const safety = useSafetyFlow();

  useEffect(() => {
    // A report closes the conversation at once; stay behind its confirmation until it closes.
    if (!chat.closed || safety.reporting || !focused) return;
    closeConversation({ conversationId });
    leave();
  }, [chat.closed, safety.reporting, focused]);

  const other = chat.conversation?.other;
  const name = other?.name ?? '';
  const target = other ? { userId: other.id, conversationId, name, context: ReportContext.CHAT } : null;

  const choosePhoto = async () => {
    const image = await pickChatPhoto();
    if (image) showSendResult(await chat.sendPhoto(image));
  };

  return (
    <SafeAreaView className="flex-1 bg-background" edges={['top', 'bottom']}>
      <View className="flex-row items-center gap-2.5 border-b border-border px-2 pb-2.5 pt-1.5">
        <Pressable
          className="size-9 items-center justify-center"
          onPress={leave}
          hitSlop={8}
          aria-label={t('common.back')}
        >
          <ChevronLeft size={26} color={colors.ink2} />
        </Pressable>
        <View className="flex-1 flex-row items-center gap-2.5">
          <Avatar url={other?.photoUrl} size={38} />
          <Text className="flex-1 text-[15px] font-bold" numberOfLines={1}>
            {name}
          </Text>
        </View>
        <Pressable
          className="size-[38px] items-center justify-center"
          onPress={() => setMenu(true)}
          disabled={!other || safety.pending}
          hitSlop={6}
          aria-label={t('safety.menu.open')}
        >
          {safety.pending ? (
            <ActivityIndicator color={colors.primary} />
          ) : (
            <EllipsisVertical size={20} color={colors.ink2} />
          )}
        </Pressable>
      </View>

      <KeyboardView>
        {chat.status === 'loading' ? (
          <View className="flex-1 items-center justify-center">
            <ActivityIndicator color={colors.primary} />
          </View>
        ) : chat.status === 'error' ? (
          <View className="flex-1 items-center justify-center gap-3 px-8">
            <Text className="text-center text-muted-foreground">{t('chat.messagesError')}</Text>
            <Button variant="outline" size="sm" onPress={() => void chat.reload()}>
              <RefreshCw size={16} color={colors.primary} />
              <Text>{t('common.retry')}</Text>
            </Button>
          </View>
        ) : (
          <FlatList
            inverted
            data={chat.items}
            keyExtractor={(item) => item.key}
            keyboardDismissMode="interactive"
            keyboardShouldPersistTaps="handled"
            contentContainerClassName="py-3"
            onEndReached={() => void chat.loadOlder()}
            onEndReachedThreshold={0.4}
            ListHeaderComponent={chat.otherTyping ? <TypingDots /> : undefined}
            ListFooterComponent={
              chat.loadingOlder ? <ActivityIndicator className="py-3" color={colors.primary} /> : undefined
            }
            ListEmptyComponent={
              <View className="items-center gap-3 px-8 py-16">
                <Avatar url={other?.photoUrl} size={96} />
                <Text className="text-center text-muted-foreground">
                  {t('chat.conversationEmpty', { name })}
                </Text>
              </View>
            }
            renderItem={({ item, index }) => {
              const older = chat.items[index + 1];
              const separator = older ? !sameDay(older.createdAt, item.createdAt) : !chat.hasOlder;
              return (
                <View>
                  {separator ? <DaySeparator iso={item.createdAt} /> : null}
                  <MessageBubble
                    item={item}
                    seen={item.key === chat.seenKey}
                    onRetry={() => void chat.retry(item.key).then(showSendResult)}
                    onOpenPhoto={setPhoto}
                    onLongPress={
                      canUnsend(item) ? () => item.id && canUnsend(item) && setUnsendId(item.id) : undefined
                    }
                  />
                </View>
              );
            }}
          />
        )}
        <Composer
          onSend={(text) => void chat.sendText(text).then(showSendResult)}
          onPhoto={() => void choosePhoto()}
          onTyping={chat.notifyTyping}
        />
      </KeyboardView>

      <UnsendMenu
        messageId={unsendId}
        onClose={() => setUnsendId(null)}
        onUnsend={(id) => void chat.unsend(id).then(showSendResult)}
      />
      <ImageViewer url={photo} onClose={() => setPhoto(null)} />
      <SafetyMenu
        open={menu}
        name={name}
        onClose={() => setMenu(false)}
        onReport={() => {
          setMenu(false);
          if (target) safety.askReport(target);
        }}
        onBlock={() => {
          setMenu(false);
          if (target) void safety.askBlock(target);
        }}
      />
      {safety.element}
    </SafeAreaView>
  );
}
