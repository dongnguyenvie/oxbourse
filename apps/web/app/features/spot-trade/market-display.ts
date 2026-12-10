/** The quote assets a spot symbol can end with; the rest of the symbol is the base. */
const QUOTE_SUFFIX = /(USDT|USDC)$/;

/** `BTCUSDT` → `{ base: 'BTC', quote: 'USDT' }`; a symbol without a known quote is all base. */
export function splitSymbol(symbol: string): { base: string; quote: string } {
  const quote = QUOTE_SUFFIX.exec(symbol)?.[1] ?? '';
  return { base: quote ? symbol.slice(0, -quote.length) : symbol, quote };
}
