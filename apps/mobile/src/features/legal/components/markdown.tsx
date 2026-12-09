import type { ReactNode } from 'react';
import { Linking, View } from 'react-native';
import { Text } from '@/shared/ui/text';
import { cn } from '@/shared/utils/cn';
import { legalSlugFromUrl, openLegal } from '../documents';
import { ignoreError } from '@/core/observability';

/**
 * Small Markdown renderer for the legal documents: headings, paragraphs, bullet and numbered
 * lists (nested by indent), quotes, rules, **bold**, *italic*, `code` and [links](url).
 * Links to our legal pages stay in the app; others open in the browser.
 */
type Block =
  | { kind: 'heading'; level: number; text: string }
  | { kind: 'paragraph'; text: string }
  | { kind: 'quote'; text: string }
  | { kind: 'rule' }
  | { kind: 'item'; ordered: string | null; depth: number; text: string };

const HEADING = /^(#{1,6})\s+(.*?)\s*#*\s*$/;
const BULLET = /^(\s*)[-*+]\s+(.*)$/;
const NUMBERED = /^(\s*)(\d+)[.)]\s+(.*)$/;
const QUOTE = /^\s*>\s?(.*)$/;
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/;

function parseBlocks(source: string): Block[] {
  const blocks: Block[] = [];
  let open: Block | null = null;
  const push = (block: Block) => {
    blocks.push(block);
    open = block.kind === 'rule' || block.kind === 'heading' ? null : block;
  };

  for (const line of source.replace(/\r\n?/g, '\n').split('\n')) {
    let m: RegExpMatchArray | null;
    if (!line.trim()) open = null;
    else if (RULE.test(line)) push({ kind: 'rule' });
    else if ((m = line.match(HEADING))) push({ kind: 'heading', level: m[1]!.length, text: m[2]! });
    else if ((m = line.match(BULLET)))
      push({ kind: 'item', ordered: null, depth: Math.floor(m[1]!.length / 2), text: m[2]! });
    else if ((m = line.match(NUMBERED)))
      push({ kind: 'item', ordered: m[2]!, depth: Math.floor(m[1]!.length / 2), text: m[3]! });
    else if ((m = line.match(QUOTE))) {
      const current = open as Block | null;
      if (current?.kind === 'quote') current.text += ` ${m[1]}`;
      else push({ kind: 'quote', text: m[1]! });
    } else {
      const current = open as Block | null;
      if (current && current.kind !== 'rule' && current.kind !== 'heading') current.text += ` ${line.trim()}`;
      else push({ kind: 'paragraph', text: line.trim() });
    }
  }
  return blocks;
}

const INLINE = /\*\*(.+?)\*\*|__(.+?)__|\*(.+?)\*|`([^`]+)`|\[([^\]]+)\]\(([^)\s]+)\)/g;

function openLink(url: string) {
  const slug = legalSlugFromUrl(url);
  if (slug) openLegal(slug);
  else if (/^(https?|mailto|tel):/i.test(url))
    void Linking.openURL(url).catch(ignoreError('no app handles the link'));
}

function renderInline(text: string, key = 'i'): ReactNode[] {
  const nodes: ReactNode[] = [];
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    const index = m.index ?? 0;
    if (index > last) nodes.push(text.slice(last, index));
    const k = `${key}-${index}`;
    const [, bold1, bold2, italic, code, label, url] = m;
    if (bold1 ?? bold2)
      nodes.push(
        <Text key={k} className="font-bold">
          {renderInline((bold1 ?? bold2)!, k)}
        </Text>,
      );
    else if (italic)
      nodes.push(
        <Text key={k} className="italic">
          {renderInline(italic, k)}
        </Text>,
      );
    else if (code)
      nodes.push(
        <Text key={k} className="font-mono text-sm">
          {code}
        </Text>,
      );
    else
      nodes.push(
        <Text key={k} className="font-semibold text-primary underline" onPress={() => openLink(url!)}>
          {renderInline(label!, k)}
        </Text>,
      );
    last = index + m[0].length;
  }
  if (last < text.length) nodes.push(text.slice(last));
  return nodes;
}

const HEADING_CLASS = [
  'font-display text-2xl',
  'text-xl font-bold',
  'text-lg font-bold',
  'text-base font-bold',
];

export function Markdown({ source }: { source: string }) {
  return (
    <View className="gap-3">
      {parseBlocks(source).map((block, i) => {
        const key = String(i);
        switch (block.kind) {
          case 'heading':
            return (
              <Text
                key={key}
                role="heading"
                className={cn('pt-2', HEADING_CLASS[Math.min(block.level, 4) - 1])}
              >
                {renderInline(block.text, key)}
              </Text>
            );
          case 'rule':
            return <View key={key} className="my-1 h-px bg-border" />;
          case 'quote':
            return (
              <View key={key} className="border-l-4 border-primary/40 pl-3">
                <Text className="text-muted-foreground">{renderInline(block.text, key)}</Text>
              </View>
            );
          case 'item':
            return (
              <View key={key} className="-mt-1 flex-row gap-2" style={{ paddingLeft: block.depth * 16 }}>
                <Text className="min-w-4 text-muted-foreground">
                  {block.ordered ? `${block.ordered}.` : '•'}
                </Text>
                <Text className="flex-1 leading-6">{renderInline(block.text, key)}</Text>
              </View>
            );
          default:
            return (
              <Text key={key} className="leading-6">
                {renderInline(block.text, key)}
              </Text>
            );
        }
      })}
    </View>
  );
}
