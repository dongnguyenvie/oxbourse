import { Tabs } from 'expo-router';
import { House, Images, MessageCircle, Settings } from 'lucide-react-native';
import { useTranslation } from 'react-i18next';
import { ChatEvents, unreadLabel, useConversations } from '@/features/chat';
import { COLORS } from '@/shared/theme/colors';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

const BADGE = {
  backgroundColor: COLORS.rose,
  color: COLORS.white,
  fontSize: 10,
  fontFamily: 'PlusJakartaSans_800ExtraBold',
} as const;

/** Home, Chats, Gallery and Settings: labelled icons, accent when active, a count badge on Chats. */
export default function TabsLayout() {
  const { t } = useTranslation();
  const palette = useThemeColors();
  // CHA-20: unread messages over open conversations.
  const { unreadMessages } = useConversations();
  return (
    <>
      <ChatEvents />
      <Tabs
        screenOptions={{
          headerShown: false,
          tabBarActiveTintColor: palette.accent,
          tabBarInactiveTintColor: palette.muted,
          tabBarLabelStyle: { fontSize: 10, fontFamily: 'PlusJakartaSans_700Bold' },
          tabBarStyle: {
            backgroundColor: palette.surface,
            borderTopColor: palette.line,
            borderTopWidth: 1,
            elevation: 0,
          },
          tabBarBadgeStyle: BADGE,
        }}
      >
        <Tabs.Screen
          name="home"
          options={{ title: t('tabs.home'), tabBarIcon: ({ color }) => <House size={22} color={color} /> }}
        />
        <Tabs.Screen
          name="chat"
          options={{
            title: t('tabs.chat'),
            tabBarBadge: unreadMessages > 0 ? unreadLabel(unreadMessages) : undefined,
            tabBarIcon: ({ color }) => <MessageCircle size={22} color={color} />,
          }}
        />
        <Tabs.Screen
          name="gallery"
          options={{
            title: t('tabs.gallery'),
            tabBarIcon: ({ color }) => <Images size={22} color={color} />,
          }}
        />
        <Tabs.Screen
          name="settings"
          options={{
            title: t('tabs.settings'),
            tabBarIcon: ({ color }) => <Settings size={22} color={color} />,
          }}
        />
      </Tabs>
    </>
  );
}
