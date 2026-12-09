import { useLocalSearchParams } from 'expo-router';
import { BannedScreen, type BannedParams } from '@/features/auth';

export default function BannedRoute() {
  const params = useLocalSearchParams<BannedParams>();
  return <BannedScreen {...params} />;
}
