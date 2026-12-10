# @repo/email

Transactional email templates for Boilerplate, built with
[React Email](https://react.email/docs/introduction).

## What this package does and does not do

It **renders**. Given a template name and its props it returns a subject, an
HTML body and a plain-text body.

It **does not send**. There is no transport, no API key, no retry policy and no
address book here. Delivery belongs to whoever owns the queue, so that editing a
template never puts you near sending credentials.

```typescript
import { renderEmail } from '@repo/email';

const mail = await renderEmail(templateName, props);

await transport.send({ to: user.email, ...mail });
```

## Previewing

```bash
pnpm --filter @repo/email dev     # http://localhost:3003
```

Each template declares `PreviewProps`, so the dev server renders it with
realistic data on load. The preview UI's **Linter** tab flags dead links and
mail-client incompatibilities.

## Templates

Every template takes a `locale` prop (`en` | `vi`, default `en`); staff mail to the support inbox is English.

| Name | Sent when |
|---|---|
| `otp-code` | A member asks to sign in with email; carries the one-time code |
| `email-changed-notice` | The account email changed; goes to the previous address (ACC-47) |
| `data-export-ready` | The personal data export is ready (ACC-142) |
| `support-request-received` | A support request came in: full request to the support inbox, acknowledgement to the requester |
| `support-request-reply` | A support request is closed with a note; carries the reply |
| `admin-invite` | An admin console account was created (ADM-20) |
| `ledger-drift-alert` | A reconciliation run recorded drift; staff with `exchange:ledger_read` (LED-53) |
| `wallet-alert` | A reorged credited deposit, a hot wallet over its limit or chain drift; staff with `exchange:wallet_approve` (WAL-36) |
| `marketing-campaign` | An admin sends a marketing / re-engagement campaign (MKT-7) |

Copy lives next to each template, keyed by locale, so a template and its
translations change together.

Add further templates here as they're needed, registering each in
`src/index.ts`'s `EmailTemplates`/`registry`.

Template names are a **wire value**: the Rust API names a template by string when it enqueues a
mail, and a job enqueued before a deploy has to still resolve after it, so renaming a key is a
breaking change even though the type system will not say so (the mailer answers
`ErrUnknownTemplate`).

## Conventions worth knowing

- **Every colour arrives inline.** Mail clients strip `<style>` blocks and
  cannot be relied on for `var()`. `src/theme.ts` holds the palette as literal hex.
- **No `{{placeholders}}`.** Anything variable is a prop, including
  `manageNotificationsUrl`. A mustache placeholder would ship as a dead link
  because nothing in this package substitutes it.
- **Absolute dates, never relative.** Mail is read at an unknown delay from when
  it was sent, so "in 3 days" can be wrong by the time anyone sees it.
- **Plain text is always sent.** Some clients render it instead of the HTML, and
  a multipart message without it is far likelier to be marked as spam.

## Wiring into apps/rust-api

`apps/rust-api` is Rust, so it never imports this package. `pnpm --filter @repo/email build` (tsup)
emits `dist/`, and `pnpm --filter @repo/email export:rust` (`scripts/export-templates.mjs`) renders
every template and locale to HTML, text and subject files with `{{.key}}` / `{{esc .key}}`
placeholders in `apps/rust-api/crates/infra/mailer/templates/gen` (gitignored, ENG-545). The mailer
crate reads that folder's manifest and renders by substitution; until it is exported a send fails
with `MailError::NotGenerated`. A new or changed template therefore needs an entry in `TEMPLATES`
of the export script and a rerun of `export:rust`; `pnpm generate` does both builds.
