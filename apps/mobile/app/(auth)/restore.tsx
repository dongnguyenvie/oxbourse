import { useLocalSearchParams } from 'expo-router';
import { RestoreAccountScreen, type RestoreAccountParams } from '@/features/auth';

export default function RestoreAccountRoute() {
  const params = useLocalSearchParams<RestoreAccountParams>();
  return <RestoreAccountScreen {...params} />;
}
