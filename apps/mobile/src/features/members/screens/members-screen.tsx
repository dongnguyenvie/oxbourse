import { MessageCircle } from 'lucide-react-native';
import { useState } from 'react';
import { ActivityIndicator, FlatList, RefreshControl, TextInput, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { errorMessage } from '@/core/api';
import { useToast } from '@/shared/components/toast';
import { LoadError } from '@/shared/components/load-error';
import { Avatar } from '@/shared/ui/avatar';
import { Button } from '@/shared/ui/button';
import { Skeleton } from '@/shared/ui/skeleton';
import { Text } from '@/shared/ui/text';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { useMembers } from '../hooks/use-members';
import { useMessageMember } from '../hooks/use-message-member';

/** The member directory: each row has a Message button that opens the conversation. */
export function MembersScreen() {
  const { t } = useTranslation();
  const palette = useThemeColors();
  const toast = useToast();
  const [query, setQuery] = useState('');
  const members = useMembers(query);
  const opener = useMessageMember();

  const open = async (memberId: string) => {
    const result = await opener.message(memberId);
    if (!result.ok) toast.show(errorMessage(t, 'members', result.error));
  };

  const search = (
    <View className="px-[18px] py-2">
      <TextInput
        className="min-h-[42px] rounded-[21px] border border-border bg-muted px-3.5 py-2.5 font-sans text-sm text-foreground"
        placeholder={t('members.search')}
        placeholderTextColor={palette.muted}
        value={query}
        onChangeText={setQuery}
        autoCapitalize="none"
        autoCorrect={false}
        maxLength={100}
        returnKeyType="search"
      />
    </View>
  );

  // One scroll view for every state so `contentInsetAdjustmentBehavior` keeps the search and rows below the header.
  return (
    <FlatList
      className="flex-1 bg-background"
      contentInsetAdjustmentBehavior="automatic"
      data={members.status === 'loading' || members.status === 'error' ? [] : members.items}
      keyExtractor={(m) => m.id}
      keyboardShouldPersistTaps="handled"
      ListHeaderComponent={search}
      renderItem={({ item }) => (
        <View className="flex-row items-center gap-3 px-[18px] py-2.5">
          <Avatar url={item.photoUrl} size={52} />
          <Text className="flex-1 text-[15px] font-bold" numberOfLines={1}>
            {item.name}
          </Text>
          <Button
            variant="outline"
            size="sm"
            onPress={() => void open(item.id)}
            disabled={opener.pending}
            aria-label={t('members.message')}
          >
            <MessageCircle size={16} color={palette.accent} />
            <Text>{t('members.message')}</Text>
          </Button>
        </View>
      )}
      onEndReached={members.loadMore}
      onEndReachedThreshold={0.5}
      refreshControl={
        <RefreshControl
          refreshing={members.refreshing}
          onRefresh={members.refresh}
          tintColor={palette.accent}
        />
      }
      contentContainerClassName="grow pb-8"
      ListFooterComponent={
        members.loadingMore ? <ActivityIndicator className="py-3" color={palette.accent} /> : undefined
      }
      ListEmptyComponent={
        members.status === 'loading' ? (
          <View>
            {[0, 1, 2, 3, 4].map((key) => (
              <View key={key} className="flex-row items-center gap-3 px-[18px] py-2.5">
                <Skeleton className="size-[52px] rounded-full" />
                <Skeleton className="h-4 w-28" />
              </View>
            ))}
          </View>
        ) : members.status === 'error' ? (
          <LoadError
            className="flex-1"
            title={t('members.loadError')}
            error={members.error}
            ns="members"
            onRetry={members.refresh}
          />
        ) : (
          <View className="flex-1 items-center justify-center px-8 py-16">
            <Text className="text-center text-muted-foreground">
              {query.trim() ? t('members.noMatches') : t('members.empty')}
            </Text>
          </View>
        )
      }
    />
  );
}
