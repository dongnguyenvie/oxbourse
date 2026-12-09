import type { LucideIcon } from 'lucide-react-native';
import { Flame } from 'lucide-react-native';
import { View } from 'react-native';
import { GradientFill } from '@/shared/ui/gradient';
import { COLORS } from '@/shared/theme/colors';

/** Rounded gradient tile with an icon; the brand mark at the top of auth cards. */
export function LogoMark({
  icon: Icon = Flame,
  kind = 'brand',
  size = 52,
}: {
  icon?: LucideIcon;
  kind?: 'brand' | 'plum';
  size?: number;
}) {
  return (
    <View
      className="items-center justify-center self-center"
      style={{
        width: size,
        height: size,
        borderRadius: size * 0.3,
        shadowColor: kind === 'brand' ? COLORS.rose : COLORS.plum,
        shadowOpacity: 0.5,
        shadowRadius: 8,
        shadowOffset: { width: 0, height: 6 },
        elevation: 6,
      }}
    >
      <GradientFill kind={kind} style={{ borderRadius: size * 0.3 }} />
      <Icon size={size * 0.5} color={COLORS.white} />
    </View>
  );
}
