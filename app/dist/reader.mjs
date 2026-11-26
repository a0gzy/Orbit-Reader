export const PAGE_SIZE = 1200;
export function pageCount(text) { return Math.max(1, Math.ceil(Array.from(text).length / PAGE_SIZE)); }
export function clampPage(text, page) {
  return Math.max(0, Math.min(pageCount(text) - 1, Number.isSafeInteger(page) ? page : 0));
}
export function pageText(text, page) {
  const index = clampPage(text, page) * PAGE_SIZE;
  return Array.from(text).slice(index, index + PAGE_SIZE).join('');
}

// Moon+ position grammar, not proof of offset compatibility.
function decimal(value, bits) {
  if (!/^[+-]?\d+$/.test(value)) throw new Error('Invalid position integer');
  const number = BigInt(value);
  const bound = 1n << BigInt(bits - 1);
  if (number < -bound || number >= bound) throw new Error('Position integer overflow');
  return number;
}
export function parsePositionString(value) {
  if (value == null || value === '') return { position: 0n, chapter: 0, split: 0 };
  if (typeof value !== 'string') throw new Error('Invalid position string');
  const hash = value.indexOf('#'), at = value.indexOf('@'), colon = value.indexOf(':');
  const start = hash === -1 ? 0 : hash + 1;
  if (colon !== -1 && colon < start) throw new Error('Invalid position delimiters');
  const position = decimal(value.slice(start, colon === -1 ? undefined : colon), 64);
  if (hash !== -1 && at > hash) throw new Error('Invalid split delimiter');
  const chapter = hash === -1 ? 0 : Number(decimal(value.slice(0, at === -1 ? hash : at), 32));
  const split = at === -1 || hash === -1 ? 0 : Number(decimal(value.slice(at + 1, hash), 32));
  return { position: position < 0n ? 0n : position, chapter, split };
}

export const COORDINATES = 'orbit-unicode-v1';
export function restoredPage(book) {
  // Never interpret an untagged original offset as an Orbit offset.
  if (book.coordinates === COORDINATES && typeof book.position === 'string') {
    try {
      const parsed = parsePositionString(book.position);
      if (parsed.chapter === 0 && parsed.split === 0) {
        const last = BigInt(pageCount(book.text) - 1);
        const page = parsed.position / BigInt(PAGE_SIZE);
        return Number(page > last ? last : page);
      }
    } catch { /* Recover the previous local page if a stored record is damaged. */ }
  }
  return clampPage(book.text, book.page);
}
export function withPage(book, page) {
  page = clampPage(book.text, page);
  return { ...book, page, coordinates: COORDINATES, position: String(page * PAGE_SIZE) };
}
