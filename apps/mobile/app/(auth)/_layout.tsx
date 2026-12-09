import { Stack } from 'expo-router';
import { useAuthRoute } from '@/features/auth';

export default function AuthLayout() {
  const route = useAuthRoute();
  return (
    <Stack screenOptions={{ headerShown: false }}>
      <Stack.Protected guard={route === 'auth'}>
        <Stack.Screen name="welcome" />
        <Stack.Screen name="email" />
        <Stack.Screen name="code" />
        <Stack.Screen name="restore" />
        <Stack.Screen name="banned" />
      </Stack.Protected>
      <Stack.Protected guard={route === 'consent'}>
        <Stack.Screen name="consent" />
      </Stack.Protected>
    </Stack>
  );
}
