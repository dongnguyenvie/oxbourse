import { Redirect } from 'expo-router';
import { useAuthRoute } from '../hooks/use-auth-route';
import { routes } from '@/core/navigation/routes';

const TARGET = {
  auth: routes.welcome,
  consent: routes.consent,
  onboarding: routes.onboarding,
  tabs: routes.home,
} as const;

export function StartScreen() {
  const route = useAuthRoute();
  if (route === 'loading') return null;
  return <Redirect href={TARGET[route]} />;
}
