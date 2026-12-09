use super::ChatsProvider;

pub(super) fn viewing_key(user_id: &str, conversation_id: &str) -> String {
    format!("chats:viewing:{user_id}:{conversation_id}")
}

impl ChatsProvider {
    /// NTF-2, for the notifications push gate: whether the member has the conversation open right
    /// now. A cache error is "not viewing", so the push goes out.
    pub async fn is_viewing(&self, user_id: &str, conversation_id: &str) -> bool {
        matches!(
            self.cache.get(&viewing_key(user_id, conversation_id)).await,
            Ok(Some(_))
        )
    }
}
