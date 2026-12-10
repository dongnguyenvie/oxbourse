import { createElement, type ComponentType } from 'react';
import { render } from '@react-email/render';
import { OtpCode, otpCodeCopy, type OtpCodeProps } from './templates/otp-code';
import {
  EmailChangedNotice,
  emailChangedNoticeCopy,
  type EmailChangedNoticeProps,
} from './templates/email-changed-notice';
import {
  DataExportReady,
  dataExportReadyCopy,
  type DataExportReadyProps,
} from './templates/data-export-ready';
import { AdminInvite, adminInviteCopy, type AdminInviteProps } from './templates/admin-invite';
import {
  LedgerDriftAlert,
  ledgerDriftAlertCopy,
  type LedgerDriftAlertProps,
} from './templates/ledger-drift-alert';
import { WalletAlert, walletAlertCopy, type WalletAlertProps } from './templates/wallet-alert';
import {
  SupportRequestReceived,
  supportRequestReceivedSubject,
  type SupportRequestReceivedProps,
} from './templates/support-request-received';
import {
  SupportRequestReply,
  supportRequestReplyCopy,
  type SupportRequestReplyProps,
} from './templates/support-request-reply';
import {
  MarketingCampaign,
  fillCampaignText,
  type MarketingCampaignProps,
} from './templates/marketing-campaign';

/**
 * Every template, keyed by the name a queued job carries.
 *
 * The name is a stable wire value: a job enqueued before a deploy must still
 * resolve after it, so renaming a key is a breaking change even though nothing
 * in the type system says so.
 */
export interface EmailTemplates {
  'otp-code': OtpCodeProps;
  'email-changed-notice': EmailChangedNoticeProps;
  'support-request-received': SupportRequestReceivedProps;
  'support-request-reply': SupportRequestReplyProps;
  'admin-invite': AdminInviteProps;
  'ledger-drift-alert': LedgerDriftAlertProps;
  'wallet-alert': WalletAlertProps;
  'data-export-ready': DataExportReadyProps;
  'marketing-campaign': MarketingCampaignProps;
}

export type EmailTemplateName = keyof EmailTemplates;

interface TemplateEntry<P> {
  component: ComponentType<P>;
  subject: (props: P) => string;
}

const registry: { [K in EmailTemplateName]: TemplateEntry<EmailTemplates[K]> } = {
  'otp-code': {
    component: OtpCode,
    subject: (p) => otpCodeCopy[p.locale ?? 'en'].subject(p.code),
  },
  'email-changed-notice': {
    component: EmailChangedNotice,
    subject: (p) => emailChangedNoticeCopy[p.locale ?? 'en'].subject,
  },
  'support-request-received': {
    component: SupportRequestReceived,
    subject: supportRequestReceivedSubject,
  },
  'support-request-reply': {
    component: SupportRequestReply,
    subject: (p) => supportRequestReplyCopy[p.locale ?? 'en'].subject,
  },
  'admin-invite': {
    component: AdminInvite,
    subject: (p) => adminInviteCopy[p.locale ?? 'en'].subject,
  },
  'ledger-drift-alert': {
    component: LedgerDriftAlert,
    subject: (p) => ledgerDriftAlertCopy[p.locale ?? 'en'].subject,
  },
  'wallet-alert': {
    component: WalletAlert,
    subject: (p) => walletAlertCopy[p.locale ?? 'en'].alerts[p.alert].subject,
  },
  'data-export-ready': {
    component: DataExportReady,
    subject: (p) => dataExportReadyCopy[p.locale ?? 'en'].subject,
  },
  'marketing-campaign': {
    component: MarketingCampaign,
    subject: (p) => fillCampaignText(p.subject, p.firstName, p.locale ?? 'en'),
  },
};

export interface RenderedEmail {
  subject: string;
  html: string;
  /**
   * Always sent alongside the HTML. Some clients render it instead, and a
   * multipart message without it is far more likely to be marked as spam.
   */
  text: string;
}

/**
 * Every template's single `<Heading as="h1">` (`components/heading.tsx`)
 * would otherwise come out SHOUTING IN ALL CAPS — html-to-text's default
 * `format: 'heading'` upper-cases by convention. Purely a text-conversion
 * setting: nothing here touches the HTML, which never applied that styling.
 */
const PLAIN_TEXT_OPTIONS = {
  selectors: (['h1', 'h2', 'h3', 'h4', 'h5', 'h6'] as const).map((selector) => ({
    selector,
    format: 'heading' as const,
    options: { uppercase: false },
  })),
};

/**
 * Render a template to the three parts a transport needs.
 *
 * This package deliberately does not send: it has no transport, no API key and
 * no retry policy. Delivery belongs to whoever owns the queue, so that a
 * template change never touches sending credentials.
 */
export async function renderEmail<K extends EmailTemplateName>(
  name: K,
  props: EmailTemplates[K],
): Promise<RenderedEmail> {
  const entry = registry[name];
  // The registry is keyed by the same union `name` comes from, but TS resolves
  // the lookup to a union of entries rather than the matching one, so the
  // component type has to be re-asserted here.
  const element = createElement(entry.component as ComponentType<EmailTemplates[K]>, props);

  const [html, text] = await Promise.all([
    render(element),
    render(element, { plainText: true, htmlToTextOptions: PLAIN_TEXT_OPTIONS }),
  ]);

  return { subject: entry.subject(props), html, text };
}

/** Template names, for validating a job payload before it reaches renderEmail. */
export const emailTemplateNames = Object.keys(registry) as EmailTemplateName[];

export function isEmailTemplateName(value: unknown): value is EmailTemplateName {
  return typeof value === 'string' && Object.prototype.hasOwnProperty.call(registry, value);
}

export { theme } from './theme';
export type { EmailLocale, OtpCodeProps } from './templates/otp-code';
export type { EmailChangedNoticeProps } from './templates/email-changed-notice';
export type { SupportRequestReceivedProps } from './templates/support-request-received';
export type { AdminInviteProps } from './templates/admin-invite';
export type { LedgerDriftAlertProps } from './templates/ledger-drift-alert';
export type { WalletAlertProps } from './templates/wallet-alert';
export type { DataExportReadyProps } from './templates/data-export-ready';
export type { SupportRequestReplyProps } from './templates/support-request-reply';
export type { MarketingCampaignProps } from './templates/marketing-campaign';
