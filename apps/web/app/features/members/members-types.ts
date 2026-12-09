import type { MemberCard } from '~/core/api/__generated__/member/models';

export type MemberItem = MemberCard;

/** Page size of the directory (the API allows 1..50, 20 by default). */
export const MEMBERS_PAGE = 20;
