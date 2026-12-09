/**
 * Public API of the `chat` feature (R4, ENG-458): code outside `features/chat/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as ChatConversation } from './components/conversation.vue';
export { default as ChatConversationList } from './components/conversation-list.vue';
export { default as ChatListener } from './components/listener.vue';
export { default as ChatPanes } from './components/panes.vue';
export { useChatInbox } from './composables/use-chat-inbox';
