import { useLocalSearchParams } from 'expo-router';
import { SupportScreen } from '@/features/support';

export default function SupportRoute() {
  const { category } = useLocalSearchParams<{ category?: string }>();
  return <SupportScreen category={category} />;
}
