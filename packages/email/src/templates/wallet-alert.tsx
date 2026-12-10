import { Section, Text } from '@react-email/components';
import { CtaButton } from '../components/cta-button';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { theme } from '../theme';
import type { EmailLocale } from './otp-code';

type WalletAlertKind = 'deposit-reorged' | 'hot-wallet-over-limit' | 'chain-drift';

/**
 * Staff mail: a wallet alert (WAL-36). Sent to the staff whose role grants
 * `exchange:wallet_approve`; it carries an id, never an amount.
 */
export interface WalletAlertProps {
  /** Which alert. */
  alert: WalletAlertKind;
  /** The deposit id (`deposit-reorged`) or the asset network id (the others). */
  referenceId: string;
  /** The admin console. */
  adminUrl: string;
  locale?: EmailLocale;
}

interface AlertCopy {
  subject: string;
  heading: string;
  body: string;
  referenceLabel: string;
}

interface WalletAlertCopy {
  alerts: Record<WalletAlertKind, AlertCopy>;
  cta: string;
  footerReason: string;
}

export const walletAlertCopy: Record<EmailLocale, WalletAlertCopy> = {
  en: {
    alerts: {
      'deposit-reorged': {
        subject: 'A credited deposit was reorged out',
        heading: 'Credited deposit reorged',
        body: 'The block of a credited deposit left the chain. The member keeps the credit until staff post an adjustment: check the transaction now.',
        referenceLabel: 'Deposit',
      },
      'hot-wallet-over-limit': {
        subject: 'The hot wallet is over its limit',
        heading: 'Hot wallet over limit',
        body: 'The hot wallet holds more than its limit on a network. Nothing moves to cold storage automatically: move the excess.',
        referenceLabel: 'Asset network',
      },
      'chain-drift': {
        subject: 'Chain reconciliation found drift',
        heading: 'Chain drift detected',
        body: 'The balances on chain differ from what the ledger owes on a network. Nothing was corrected automatically.',
        referenceLabel: 'Asset network',
      },
    },
    cta: 'Open the admin console',
    footerReason: 'You are receiving this because your admin role approves wallet operations.',
  },
  vi: {
    alerts: {
      'deposit-reorged': {
        subject: 'Một khoản nạp đã ghi có bị loại khỏi chuỗi',
        heading: 'Khoản nạp bị reorg',
        body: 'Khối chứa một khoản nạp đã ghi có không còn trên chuỗi. Thành viên vẫn giữ số tiền cho đến khi nhân viên tạo bút toán điều chỉnh: hãy kiểm tra giao dịch ngay.',
        referenceLabel: 'Khoản nạp',
      },
      'hot-wallet-over-limit': {
        subject: 'Ví nóng vượt hạn mức',
        heading: 'Ví nóng vượt hạn mức',
        body: 'Ví nóng đang giữ nhiều hơn hạn mức trên một mạng. Hệ thống không tự chuyển sang ví lạnh: hãy chuyển phần vượt.',
        referenceLabel: 'Mạng của tài sản',
      },
      'chain-drift': {
        subject: 'Đối soát on-chain phát hiện chênh lệch',
        heading: 'Phát hiện chênh lệch on-chain',
        body: 'Số dư trên chuỗi lệch so với số sổ cái đang nợ trên một mạng. Hệ thống không tự sửa.',
        referenceLabel: 'Mạng của tài sản',
      },
    },
    cta: 'Mở trang quản trị',
    footerReason: 'Bạn nhận được email này vì vai trò quản trị của bạn được duyệt thao tác ví.',
  },
};

export const walletAlertPreviewProps = {
  alert: 'deposit-reorged',
  referenceId: '0192f3a0-7b1c-7c3e-9a53-5d1f2e8b4c10',
  adminUrl: 'http://localhost:3000/admin',
  locale: 'en',
} satisfies WalletAlertProps;

export function WalletAlert({ alert, referenceId, adminUrl, locale = 'en' }: WalletAlertProps) {
  const copy = walletAlertCopy[locale];
  const text = copy.alerts[alert];
  return (
    <Layout preview={text.subject} lang={locale} footerReason={copy.footerReason}>
      <Heading>{text.heading}</Heading>
      <Paragraph>{text.body}</Paragraph>

      <Section
        style={{
          margin: '20px 0 0',
          padding: '16px',
          backgroundColor: theme.color.paperAlt,
          border: `1px solid ${theme.color.line}`,
          borderRadius: theme.size.radius,
          textAlign: 'center',
        }}
      >
        <Text style={{ margin: '0 0 6px', fontSize: 13, color: theme.color.inkSoft }}>
          {text.referenceLabel}
        </Text>
        <Text
          style={{
            margin: 0,
            fontSize: 15,
            fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
            color: theme.color.ink,
            wordBreak: 'break-all',
          }}
        >
          {referenceId}
        </Text>
      </Section>

      <CtaButton href={adminUrl}>{copy.cta}</CtaButton>
    </Layout>
  );
}

function WalletAlertPreview(props: Partial<WalletAlertProps>) {
  return <WalletAlert {...walletAlertPreviewProps} {...props} />;
}

WalletAlertPreview.PreviewProps = walletAlertPreviewProps;

export default WalletAlertPreview;
