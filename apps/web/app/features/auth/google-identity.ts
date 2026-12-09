import { loadScript } from './script-loader';

/**
 * Google Identity Services (accounts.google.com/gsi/client). The button is
 * Google's own, rendered into our container; its callback hands back the id
 * token (`credential`) that `signInWithGoogle` verifies (ACC-13).
 */

const GSI_SRC = 'https://accounts.google.com/gsi/client';

interface GoogleCredentialResponse {
  credential: string;
}

interface GoogleAccountsId {
  initialize(config: {
    client_id: string;
    callback: (response: GoogleCredentialResponse) => void;
    ux_mode?: 'popup' | 'redirect';
    auto_select?: boolean;
    cancel_on_tap_outside?: boolean;
  }): void;
  renderButton(
    parent: HTMLElement,
    options: {
      type?: 'standard' | 'icon';
      theme?: 'outline' | 'filled_blue' | 'filled_black';
      size?: 'large' | 'medium' | 'small';
      text?: 'signin_with' | 'signup_with' | 'continue_with' | 'signin';
      shape?: 'rectangular' | 'pill' | 'circle' | 'square';
      width?: number;
      locale?: string;
    },
  ): void;
}

declare global {
  interface Window {
    google?: { accounts: { id: GoogleAccountsId } };
  }
}

/** Renders the Google button into `parent`; `onIdToken` runs once per completed sign-in. */
export async function renderGoogleButton(
  parent: HTMLElement,
  options: { clientId: string; locale: string; onIdToken: (idToken: string) => void },
): Promise<void> {
  await loadScript(GSI_SRC);
  const id = window.google?.accounts.id;
  if (!id) throw new Error('Google Identity Services unavailable');
  id.initialize({
    client_id: options.clientId,
    ux_mode: 'popup',
    auto_select: false,
    callback: (response) => options.onIdToken(response.credential),
  });
  parent.replaceChildren();
  id.renderButton(parent, {
    type: 'standard',
    theme: 'outline',
    size: 'large',
    text: 'continue_with',
    shape: 'pill',
    width: Math.min(parent.clientWidth || 320, 400),
    locale: options.locale,
  });
}
