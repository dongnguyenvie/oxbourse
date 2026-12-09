import { CtaButton } from '../components/cta-button';
import { Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import type { EmailLocale } from './otp-code';

/**
 * Marketing / re-engagement mail (notifications.md MKT-7). The admin writes subject, preview line and
 * body per locale; the body is plain text, a blank line starts a new paragraph, and `{firstName}` is the
 * only merge field. The footer always carries the unsubscribe link (MKT-15); the List-Unsubscribe headers
 * are added by the sender, not here.
 */
export interface MarketingCampaignProps {
  subject: string;
  preview: string;
  body: string;
  firstName?: string | null;
  ctaLabel?: string | null;
  ctaUrl?: string | null;
  /** Public web page that confirms the opt-out (MKT-15). */
  unsubscribeUrl: string;
  locale?: EmailLocale;
}

interface CampaignCopy {
  fallbackName: string;
  footerReason: string;
  unsubscribe: string;
}

export const marketingCampaignCopy: Record<EmailLocale, CampaignCopy> = {
  en: {
    fallbackName: 'there',
    footerReason: 'You are receiving this because you chose to get tips, news and offers from Boilerplate.',
    unsubscribe: 'Unsubscribe',
  },
  vi: {
    fallbackName: 'bạn',
    footerReason: 'Bạn nhận được email này vì đã đồng ý nhận mẹo, tin tức và ưu đãi từ Boilerplate.',
    unsubscribe: 'Hủy đăng ký',
  },
};

/** `{firstName}` → the member's first name, or the locale's fallback. */
export function fillCampaignText(
  text: string,
  firstName: string | null | undefined,
  locale: EmailLocale = 'en',
): string {
  const name = firstName?.trim() || marketingCampaignCopy[locale].fallbackName;
  return text.replace(/\{firstName\}/g, name);
}

export const marketingCampaignPreviewProps = {
  subject: 'What is new in Boilerplate, {firstName}',
  preview: 'A few things changed this week',
  body: 'Hi {firstName},\n\nThere is something new in Boilerplate this week. Open the app and take a look.\n\nSee you soon!',
  firstName: 'Alex',
  ctaLabel: 'Open Boilerplate',
  ctaUrl: 'http://localhost:3001/app',
  unsubscribeUrl: 'http://localhost:3001/unsubscribe?token=preview',
  locale: 'en',
} satisfies MarketingCampaignProps;

export function MarketingCampaign({
  preview,
  body,
  firstName,
  ctaLabel,
  ctaUrl,
  unsubscribeUrl,
  locale = 'en',
}: MarketingCampaignProps) {
  const copy = marketingCampaignCopy[locale];
  const paragraphs = fillCampaignText(body, firstName, locale)
    .split(/\n\s*\n/)
    .map((p) => p.trim())
    .filter(Boolean);
  return (
    <Layout
      preview={fillCampaignText(preview, firstName, locale)}
      lang={locale}
      footerReason={copy.footerReason}
      manageNotificationsUrl={unsubscribeUrl}
      manageNotificationsLabel={copy.unsubscribe}
    >
      {paragraphs.map((paragraph, index) => (
        <Paragraph key={index}>
          {paragraph.split('\n').map((line, i) => (
            <span key={i}>
              {i > 0 ? <br /> : null}
              {line}
            </span>
          ))}
        </Paragraph>
      ))}
      {ctaLabel && ctaUrl ? <CtaButton href={ctaUrl}>{ctaLabel}</CtaButton> : null}
    </Layout>
  );
}

function MarketingCampaignPreview(props: Partial<MarketingCampaignProps>) {
  return <MarketingCampaign {...marketingCampaignPreviewProps} {...props} />;
}

MarketingCampaignPreview.PreviewProps = marketingCampaignPreviewProps;

export default MarketingCampaignPreview;
