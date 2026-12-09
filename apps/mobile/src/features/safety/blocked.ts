import { createEmitter } from '@/core/store';

export type BlockedMember = { userId: string; matchId?: string | null; conversationId?: string | null };

const blocked = createEmitter<[member: BlockedMember]>();

/**
 * After a block or a report (SAF-3, SAF-10): every list that shows the member drops them at once
 * through `onMemberBlocked` (the member and conversation lists from their stores),
 * so safety imports none of those features (ENG-498). The refetch on focus cover the rest.
 */
export function memberBlocked({ userId, matchId = null, conversationId = null }: BlockedMember) {
  blocked.emit({ userId, matchId, conversationId });
}

export const onMemberBlocked = blocked.on;
