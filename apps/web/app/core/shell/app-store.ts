import { defineStore } from 'pinia';

/** App-shell state no feature owns. */
interface AppState {
  /** Admin layout: the sidebar folded to icons on desktop. */
  sidebarCollapsed: boolean;
  /** Text shown before every title, such as the unread count `(3)`; `''` for none (ENG-260). */
  titlePrefix: string;
}

export const useAppStore = defineStore('app', {
  state: (): AppState => ({
    sidebarCollapsed: false,
    titlePrefix: '',
  }),

  actions: {
    toggleSidebar() {
      this.sidebarCollapsed = !this.sidebarCollapsed;
    },

    setSidebarCollapsed(collapsed: boolean) {
      this.sidebarCollapsed = collapsed;
    },
  },
});
