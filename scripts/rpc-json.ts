// JSON text of the rpc directory files: two-space indent, with each endpoint's `supports` on one line so a
// file stays short (the repo keeps every file under 1,000 lines).
export function pretty(value: unknown): string {
  const text = JSON.stringify(value, null, 2);
  return `${text.replace(/"supports": \{[^{}]*\}/g, (m) => `"supports": ${JSON.stringify(JSON.parse(m.slice('"supports": '.length))).replace(/,/g, ', ').replace(/:/g, ': ')}`)}\n`;
}
