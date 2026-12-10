import type { SoftBadge } from '~/shared/ui/badge';
import { MemberStatus } from '@repo/core';

/** Pill per member status (ACC status table): sanctions read as danger, inactive states as muted. */
export const MEMBER_STATUS_BADGE: Record<MemberStatus, SoftBadge> = {
  [MemberStatus.ACTIVE]: { variant: 'soft', tone: 'success' },
  [MemberStatus.ONBOARDING]: { variant: 'soft', tone: 'accent' },
  [MemberStatus.PAUSED]: { variant: 'soft', tone: 'muted' },
  [MemberStatus.HIDDEN]: { variant: 'soft', tone: 'warning' },
  [MemberStatus.SUSPENDED]: { variant: 'soft', tone: 'warning' },
  [MemberStatus.BANNED]: { variant: 'soft', tone: 'danger' },
  [MemberStatus.DELETED]: { variant: 'soft', tone: 'muted', class: 'line-through' },
};

/** ADM-9 status filter order. */
export const MEMBER_STATUSES: MemberStatus[] = [
  MemberStatus.ONBOARDING,
  MemberStatus.ACTIVE,
  MemberStatus.PAUSED,
  MemberStatus.HIDDEN,
  MemberStatus.SUSPENDED,
  MemberStatus.BANNED,
  MemberStatus.DELETED,
];
