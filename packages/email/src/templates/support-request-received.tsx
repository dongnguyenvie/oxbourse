import { Section, Text } from '@react-email/components';
import { CtaButton } from '../components/cta-button';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { QuotedText } from '../components/quoted-text';
import { theme } from '../theme';
import type { EmailLocale } from './otp-code';

/**
 * Two audiences share one template: the support inbox (staff, English) gets the
 * full request with a link to the admin console; the requester gets an
 * acknowledgement in their language.
 */
export interface SupportRequestReceivedProps {
  audience: 'inbox' | 'member';
  /** SAFETY, BUG, … — the enum value; shown as-is to staff. */
  category: string;
  message: string;
  appVersion?: string | null;
  platform?: string | null;
  /** Requester's locale, as submitted. */
  requestLocale?: string | null;
  /** Requester's email, shown to staff. */
  requesterEmail?: string | null;
  /** Admin console link (inbox only). */
  adminUrl?: string;
  /** Language of the acknowledgement (member only). */
  locale?: EmailLocale;
}

interface ReceivedCopy {
  subject: string;
  preview: string;
  heading: string;
  body: string;
  yourMessage: string;
  footerReason: string;
}

export const supportRequestReceivedCopy: Record<EmailLocale, ReceivedCopy> = {
  en: {
    subject: 'We received your message to Boilerplate support',
    preview: 'Thanks for getting in touch. A person will read your message.',
    heading: 'We got your message',
    body: 'Thanks for contacting Boilerplate support. A person will read it and reply by email.',
    yourMessage: 'Your message',
    footerReason: 'You are receiving this because this address was used to contact Boilerplate support.',
  },
  vi: {
    subject: 'Boilerplate đã nhận được tin nhắn của bạn',
    preview: 'Cảm ơn bạn đã liên hệ. Một nhân viên sẽ đọc tin nhắn của bạn.',
    heading: 'Chúng tôi đã nhận được tin nhắn',
    body: 'Cảm ơn bạn đã liên hệ bộ phận hỗ trợ Boilerplate. Một nhân viên sẽ đọc và trả lời bạn qua email.',
    yourMessage: 'Tin nhắn của bạn',
    footerReason: 'Bạn nhận được email này vì địa chỉ này đã được dùng để liên hệ hỗ trợ Boilerplate.',
  },
};

export function supportRequestReceivedSubject(p: SupportRequestReceivedProps): string {
  if (p.audience === 'inbox') {
    const tag = p.category === 'SAFETY' ? '[SAFETY] ' : '';
    return `${tag}New support request: ${p.category}`;
  }
  return supportRequestReceivedCopy[p.locale ?? 'en'].subject;
}

export const supportRequestReceivedPreviewProps = {
  audience: 'member',
  category: 'BUG',
  message: 'The app closes when I open my chats.',
  locale: 'en',
} satisfies SupportRequestReceivedProps;

export function SupportRequestReceived(props: SupportRequestReceivedProps) {
  if (props.audience === 'inbox') return <InboxMail {...props} />;
  const copy = supportRequestReceivedCopy[props.locale ?? 'en'];
  return (
    <Layout preview={copy.preview} lang={props.locale ?? 'en'} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>
      <Paragraph>{copy.body}</Paragraph>
      <Section style={{ margin: '20px 0 0' }}>
        <Text style={{ margin: '0 0 6px', fontSize: 13, color: theme.color.inkSoft }}>
          {copy.yourMessage}
        </Text>
        <QuotedText text={props.message} />
      </Section>
    </Layout>
  );
}

function InboxMail(p: SupportRequestReceivedProps) {
  const details: [string, string | null | undefined][] = [
    ['Category', p.category],
    ['From', p.requesterEmail],
    ['App version', p.appVersion],
    ['Platform', p.platform],
    ['Locale', p.requestLocale],
  ];
  return (
    <Layout
      preview={`${p.category}: ${p.message.slice(0, 80)}`}
      lang="en"
      footerReason="You are receiving this because this address is the Boilerplate support inbox."
    >
      <Heading sub={p.category === 'SAFETY' ? 'Safety request: handle first.' : undefined}>
        New support request
      </Heading>
      <Section style={{ margin: '16px 0 0' }}>
        {details
          .filter(([, value]) => value)
          .map(([label, value]) => (
            <Text key={label} style={{ margin: 0, fontSize: 14, lineHeight: '21px', color: theme.color.ink }}>
              <strong>{label}:</strong> {value}
            </Text>
          ))}
      </Section>
      <Section style={{ margin: '16px 0 0' }}>
        <QuotedText text={p.message} />
      </Section>
      {p.adminUrl ? <CtaButton href={p.adminUrl}>Open in admin console</CtaButton> : null}
    </Layout>
  );
}

function SupportRequestReceivedPreview(props: Partial<SupportRequestReceivedProps>) {
  return <SupportRequestReceived {...supportRequestReceivedPreviewProps} {...props} />;
}

SupportRequestReceivedPreview.PreviewProps = supportRequestReceivedPreviewProps;

export default SupportRequestReceivedPreview;
