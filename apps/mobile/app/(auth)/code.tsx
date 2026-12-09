import { useLocalSearchParams } from 'expo-router';
import { SignInCodeScreen, type SignInCodeParams } from '@/features/auth';

export default function SignInCodeRoute() {
  const params = useLocalSearchParams<SignInCodeParams>();
  return <SignInCodeScreen {...params} />;
}
