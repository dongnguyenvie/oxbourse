import { Section, Text } from '@react-email/components';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { QuotedText } from '../components/quoted-text';
import { theme } from '../theme';
import type { EmailLocale } from './otp-code';

/** Member mail: the support team's reply, sent when a request is closed with a note. */
export interface SupportRequestReplyProps {
  /** The staff note, verbatim. */
  note: string;
  /** The member's original message, quoted under the reply. */
  originalMessage: string;
  locale?: EmailLocale;
}

interface ReplyCopy {
  subject: string;
  preview: string;
  heading: string;
  original: string;
  footerReason: string;
}

export const supportRequestReplyCopy: Record<EmailLocale, ReplyCopy> = {
  en: {
    subject: 'Boilerplate support replied to your message',
    preview: 'You have a reply from Boilerplate support.',
    heading: 'A reply from Boilerplate support',
    original: 'Your original message',
    footerReason: 'You are receiving this because you contacted Boilerplate support.',
  },
  vi: {
    subject: 'Bộ phận hỗ trợ Boilerplate đã trả lời bạn',
    preview: 'Bạn có một phản hồi từ bộ phận hỗ trợ Boilerplate.',
    heading: 'Phản hồi từ bộ phận hỗ trợ Boilerplate',
    original: 'Tin nhắn ban đầu của bạn',
    footerReason: 'Bạn nhận được email này vì bạn đã liên hệ bộ phận hỗ trợ Boilerplate.',
  },
};

export const supportRequestReplyPreviewProps = {
  note: 'Thanks for reporting this. It is fixed in version 1.2.',
  originalMessage: 'The app closes when I open my chats.',
  locale: 'en',
} satisfies SupportRequestReplyProps;

export function SupportRequestReply({ note, originalMessage, locale = 'en' }: SupportRequestReplyProps) {
  const copy = supportRequestReplyCopy[locale];
  return (
    <Layout preview={copy.preview} lang={locale} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>
      <Section style={{ margin: '16px 0 0' }}>
        <QuotedText text={note} />
      </Section>
      <Paragraph>{copy.original}</Paragraph>
      <Section style={{ margin: '6px 0 0', paddingLeft: 12, borderLeft: `3px solid ${theme.color.line}` }}>
        <Text style={{ margin: 0, color: theme.color.inkSoft }}>
          <QuotedText text={originalMessage} />
        </Text>
      </Section>
    </Layout>
  );
}

function SupportRequestReplyPreview(props: Partial<SupportRequestReplyProps>) {
  return <SupportRequestReply {...supportRequestReplyPreviewProps} {...props} />;
}

SupportRequestReplyPreview.PreviewProps = supportRequestReplyPreviewProps;

export default SupportRequestReplyPreview;
