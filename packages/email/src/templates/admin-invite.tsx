import { Section, Text } from '@react-email/components';
import { CtaButton } from '../components/cta-button';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { theme } from '../theme';
import type { EmailLocale } from './otp-code';

/**
 * Staff mail: an invitation to the admin console with a temporary password (ADM-20). The password
 * only works until the first password change, and sign-in still needs an authenticator (ACC-82).
 */
export interface AdminInviteProps {
  /** Display name of the role granted, e.g. `Moderator`. */
  role: string;
  temporaryPassword: string;
  /** Sign-in page of the admin console. */
  signInUrl: string;
  locale?: EmailLocale;
}

interface InviteCopy {
  subject: string;
  preview: string;
  heading: string;
  body: (role: string) => string;
  passwordLabel: string;
  steps: string;
  cta: string;
  ignore: string;
  footerReason: string;
}

export const adminInviteCopy: Record<EmailLocale, InviteCopy> = {
  en: {
    subject: 'You have been invited to the Boilerplate admin console',
    preview: 'Your temporary password for the Boilerplate admin console',
    heading: 'Welcome to the admin console',
    body: (role) =>
      `You have been given the ${role} role in the Boilerplate admin console. Sign in with this email address and the temporary password below.`,
    passwordLabel: 'Temporary password',
    steps:
      'You will be asked to set up an authenticator app and to choose a new password before you can do anything else.',
    cta: 'Open the admin console',
    ignore:
      "If you didn't expect this invitation, ignore this email and tell an admin: the password is useless without the authenticator you would set up.",
    footerReason:
      'You are receiving this because an admin of Boilerplate created an account for this address.',
  },
  vi: {
    subject: 'Bạn được mời vào trang quản trị Boilerplate',
    preview: 'Mật khẩu tạm thời cho trang quản trị Boilerplate',
    heading: 'Chào mừng đến trang quản trị',
    body: (role) =>
      `Bạn đã được cấp vai trò ${role} trong trang quản trị Boilerplate. Hãy đăng nhập bằng địa chỉ email này và mật khẩu tạm thời bên dưới.`,
    passwordLabel: 'Mật khẩu tạm thời',
    steps:
      'Bạn sẽ được yêu cầu thiết lập ứng dụng xác thực và đặt mật khẩu mới trước khi làm bất cứ điều gì khác.',
    cta: 'Mở trang quản trị',
    ignore:
      'Nếu bạn không mong đợi lời mời này, hãy bỏ qua email và báo cho một quản trị viên: mật khẩu này vô dụng nếu không có ứng dụng xác thực mà bạn sẽ thiết lập.',
    footerReason:
      'Bạn nhận được email này vì một quản trị viên Boilerplate đã tạo tài khoản cho địa chỉ này.',
  },
};

export const adminInvitePreviewProps = {
  role: 'Moderator',
  temporaryPassword: 'p3Tq9xKzR1mVb7LwYc2HfA',
  signInUrl: 'http://localhost:3000/admin',
  locale: 'en',
} satisfies AdminInviteProps;

export function AdminInvite({ role, temporaryPassword, signInUrl, locale = 'en' }: AdminInviteProps) {
  const copy = adminInviteCopy[locale];
  return (
    <Layout preview={copy.preview} lang={locale} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>
      <Paragraph>{copy.body(role)}</Paragraph>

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
          {copy.passwordLabel}
        </Text>
        <Text
          style={{
            margin: 0,
            fontSize: 20,
            lineHeight: '28px',
            fontWeight: 700,
            fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
            color: theme.color.ink,
            wordBreak: 'break-all',
          }}
        >
          {temporaryPassword}
        </Text>
      </Section>

      <Paragraph>{copy.steps}</Paragraph>
      <CtaButton href={signInUrl}>{copy.cta}</CtaButton>

      <Section style={{ margin: '20px 0 0' }}>
        <Text style={{ margin: 0, fontSize: 14, lineHeight: '21px', color: theme.color.inkSoft }}>
          {copy.ignore}
        </Text>
      </Section>
    </Layout>
  );
}

function AdminInvitePreview(props: Partial<AdminInviteProps>) {
  return <AdminInvite {...adminInvitePreviewProps} {...props} />;
}

AdminInvitePreview.PreviewProps = adminInvitePreviewProps;

export default AdminInvitePreview;
