import { useRouter } from 'expo-router';
import { useCallback } from 'react';
import { attempt, usePending, type Result } from '@/core/api';
import { createConversation } from '@/core/api/__generated__/chats/chats';
import { routes } from '@/core/navigation/routes';

/** "Message" on a member: opens (or returns) the 1-1 conversation, then shows it. */
export function useMessageMember() {
  const router = useRouter();
  const { pending, track } = usePending();
  const message = useCallback(
    (memberId: string): Promise<Result> =>
      track(async () => {
        const result = await attempt(() => createConversation({ memberId }));
        if (!result.ok) return result;
        router.push(routes.chat(result.value.conversation.id));
        return { ok: true, value: undefined };
      }),
    [router, track],
  );
  return { message, pending };
}
