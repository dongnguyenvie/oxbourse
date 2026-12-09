import { useState } from 'react';
import {
  setMarketingEmailOptIn,
  useMarketingEmailConsent,
} from '@/core/api/__generated__/notifications/notifications';
import { MemberConsentSource } from '@repo/core';
import { attempt, ok, type Result } from '@/core/api';

/** MKT-4: the marketing email consent, off until the member turns it on. */
export function useMarketingEmailOptIn() {
  const query = useMarketingEmailConsent();
  const [local, setLocal] = useState<boolean | null>(null);
  const optIn = local ?? query.data?.consent.optIn ?? false;

  async function toggle(
    value: boolean,
    source: MemberConsentSource = MemberConsentSource.SETTINGS,
  ): Promise<Result> {
    setLocal(value);
    const result = await attempt(() => setMarketingEmailOptIn({ optIn: value, source }));
    setLocal(null);
    if (result.ok) void query.refetch();
    return result.ok ? ok() : result;
  }

  return { optIn, loading: !query.data, toggle };
}
