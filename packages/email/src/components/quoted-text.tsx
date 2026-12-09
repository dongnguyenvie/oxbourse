import { Text } from '@react-email/components';
import { Fragment } from 'react';
import { theme } from '../theme';

/**
 * Text a person typed — a member's support request, a staff reply — shown
 * verbatim. React escapes the string, so any markup in it renders as the
 * characters themselves, never as HTML. Line breaks survive twice over:
 * `white-space: pre-wrap` keeps them (and runs of spaces) in the HTML, and
 * the explicit `<br />` per newline keeps them through html-to-text, which
 * ignores CSS and would otherwise collapse the plain-text part into one
 * run-on line.
 */
export function QuotedText({ text }: { text: string }) {
  const lines = text.split(/\r?\n/);
  return (
    <Text
      style={{
        margin: 0,
        fontSize: 15,
        lineHeight: '23px',
        color: theme.color.ink,
        whiteSpace: 'pre-wrap',
      }}
    >
      {lines.map((line, index) => (
        <Fragment key={index}>
          {index > 0 ? <br /> : null}
          {line}
        </Fragment>
      ))}
    </Text>
  );
}
