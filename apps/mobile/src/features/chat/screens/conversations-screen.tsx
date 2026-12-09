import { useFocusEffect, useRouter } from 'expo-router';
import { MessageCircle, UserPlus } from 'lucide-react-native';
import { useCallback } from 'react';
import { FlatList, Pressable, RefreshControl, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { InlineError, LoadError } from '@/shared/components/load-error';
import { Text } from '@/shared/ui/text';
import { ConversationRow, ConversationRowSkeleton } from '../components/conversation-row';
import { useConversations } from '../conversations-store';

import { routes } from '@/core/navigation/routes';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

/** Chat tab (CHA-21..23): conversations with messages, latest first; live through `ChatEvents`. */
export function ConversationsScreen() {
  const { t } = useTranslation();
  const router = useRouter();
  const palette = useThemeColors();
  const conversations = useConversations();

  useFocusEffect(
    useCallback(() => {
      void conversations.refresh(true);
    }, [conversations.refresh]),
  );

  return (
    <SafeAreaView className="flex-1 bg-background" edges={['top']}>
      <View className="flex-row items-center justify-between px-[18px] py-2">
        <Text className="text-2xl font-bold">{t('chat.title')}</Text>
        <Pressable
          className="size-10 items-center justify-center"
          onPress={() => router.push(routes.members)}
          hitSlop={6}
          aria-label={t('chat.newMessage')}
        >
          <UserPlus size={22} color={palette.accent} />
        </Pressable>
      </View>
      {conversations.status === 'loading' ? (
        <View>
          {[0, 1, 2, 3, 4].map((key) => (
            <ConversationRowSkeleton key={key} />
          ))}
        </View>
      ) : conversations.status === 'error' ? (
        <LoadError
          className="flex-1"
          title={t('chat.loadError')}
          error={conversations.error}
          ns="chat"
          onRetry={() => void conversations.refresh()}
        />
      ) : (
        <FlatList
          data={conversations.items}
          keyExtractor={(c) => c.id}
          renderItem={({ item }) => (
            <ConversationRow conversation={item} onPress={() => router.push(routes.chat(item.id))} />
          )}
          onEndReached={() => void conversations.loadMore()}
          onEndReachedThreshold={0.5}
          refreshControl={
            <RefreshControl
              refreshing={conversations.refreshing}
              onRefresh={() => void conversations.refresh()}
              tintColor={palette.accent}
            />
          }
          contentContainerClassName="grow pb-8"
          ListHeaderComponent={
            conversations.refreshError ? (
              <InlineError
                error={conversations.refreshError}
                ns="chat"
                onRetry={() => void conversations.refresh()}
              />
            ) : undefined
          }
          ListFooterComponent={
            conversations.loadMoreError ? (
              <InlineError
                error={conversations.loadMoreError}
                ns="chat"
                onRetry={() => void conversations.loadMore()}
              />
            ) : undefined
          }
          ListEmptyComponent={
            <View className="flex-1 items-center justify-center gap-3 px-8">
              <MessageCircle size={40} color={palette.accent} />
              <Text className="text-center text-muted-foreground">{t('chat.empty')}</Text>
            </View>
          }
        />
      )}
    </SafeAreaView>
  );
}
