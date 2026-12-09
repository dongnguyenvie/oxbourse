/** XAP-6: API key label length after trimming, live keys per member, IP allow-list size. */
export const API_KEY_LABEL = { min: 1, max: 64 } as const;
export const API_KEY_MAX_PER_MEMBER = 20;
export const API_KEY_IP_ALLOWLIST_MAX = 20;

/** XAP-7: `recvWindow` of a signed request in milliseconds (default, accepted range). */
export const API_KEY_RECV_WINDOW = { default: 5000, min: 1, max: 60000 } as const;
