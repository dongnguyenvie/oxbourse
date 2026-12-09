import { createConversation } from '~/core/api/__generated__/member/chats/chats';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ROUTES } from '~/core/navigation/routes';
import { ref } from 'vue';
import { useRouter } from '#imports';

/** The Message button: opens or returns the 1-1 conversation (`POST /v1/conversations`), then goes to it. */
export function useMessageMember() {
  const router = useRouter();
  const busyId = ref<string | null>(null);

  /** Resolves to the failure when the conversation could not be opened. */
  async function message(memberId: string): Promise<ApiFailure | null> {
    if (busyId.value) return null;
    busyId.value = memberId;
    try {
      const { conversation } = await createConversation({ memberId });
      await router.push(ROUTES.app.chatDetail(conversation.id));
      return null;
    } catch (error) {
      return errorFailure(error);
    } finally {
      busyId.value = null;
    }
  }

  return { busyId, message };
}
