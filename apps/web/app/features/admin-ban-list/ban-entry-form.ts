import { BanEntryKind } from '~/core/api/__generated__/admin/models';

/** The identifier types an admin can add by hand (MOD-23); `google:<sub>` / `apple:<sub>` for a sign-in identity. */
export const BAN_ENTRY_KINDS = [
  BanEntryKind.EMAIL,
  BanEntryKind.PHONE,
  BanEntryKind.PROVIDER_SUBJECT,
] as const;

export interface BanEntryForm {
  kind: BanEntryKind;
  /** The raw identifier: sent once, hashed by the API, never stored or shown. */
  value: string;
  reason: string;
  note: string;
}

export function emptyBanEntryForm(): BanEntryForm {
  return { kind: BanEntryKind.EMAIL, value: '', reason: '', note: '' };
}
