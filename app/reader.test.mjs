import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PAGE_SIZE, pageCount, pageText, clampPage, parsePositionString, restoredPage, withPage, COORDINATES } from './reader.mjs';
test('empty and single-page books', () => {
  assert.equal(pageCount(''), 1);
  assert.equal(pageText('Привет', 0), 'Привет');
});
test('pages preserve every character, including non-BMP text', () => {
  const text = 'Книга 📖\n'.repeat(500);
  const pages = Array.from({ length: pageCount(text) }, (_, i) => pageText(text, i));
  assert.equal(pages.join(''), text);
  assert.equal(Array.from(pages[0]).length, PAGE_SIZE);
});
test('restored and invalid positions are bounded', () => {
  const text = 'a'.repeat(PAGE_SIZE + 5);
  assert.equal(clampPage(text, 1), 1);
  assert.equal(clampPage(text, 999), 1);
  assert.equal(clampPage(text, -1), 0);
  assert.equal(clampPage(text, NaN), 0);
  assert.equal(clampPage(text, 0.5), 0);
});
test('verified DEX position grammar and negative clamp', () => {
  for (const value of [null, '', '0', '-12']) {
    assert.deepEqual(parsePositionString(value), { position: 0n, chapter: 0, split: 0 });
  }
  assert.deepEqual(parsePositionString('123:meta'), { position: 123n, chapter: 0, split: 0 });
  assert.deepEqual(parsePositionString('2#456'), { position: 456n, chapter: 2, split: 0 });
  assert.deepEqual(parsePositionString('2@3#456:meta'), { position: 456n, chapter: 2, split: 3 });
  assert.deepEqual(parsePositionString('-2@-3#-456'), { position: 0n, chapter: -2, split: -3 });
  assert.equal(parsePositionString('9223372036854775807').position, 9223372036854775807n);
});
test('position integers reject malformed values and Java overflow', () => {
  for (const value of ['1.5', ' 1', '1x', '2@#3', '2#3@4', '2:4#5', '9223372036854775808', '-9223372036854775809', '2147483648#0', '0@2147483648#0']) {
    assert.throws(() => parsePositionString(value), undefined, value);
  }
});
test('tagged offset is used for restore, legacy pages migrate without text loss', () => {
  const book = { text: '📖'.repeat(PAGE_SIZE * 3), page: 2 };
  assert.equal(restoredPage(book), 2);
  const saved = withPage(book, 1);
  assert.equal(saved.position, String(PAGE_SIZE));
  assert.equal(saved.coordinates, COORDINATES);
  assert.equal(restoredPage({ ...saved, page: 0 }), 1);
  assert.equal(book.page, 2);
  assert.equal(restoredPage({ ...saved, position: '-1' }), 0);
  assert.equal(restoredPage({ ...saved, position: '9223372036854775807' }), 2);
  assert.equal(restoredPage({ ...saved, position: 'broken' }), 1);
  assert.equal(restoredPage({ ...saved, coordinates: 'moon-reader', position: '0' }), 1);
  assert.equal(restoredPage({ ...saved, position: '2@3#0' }), 1);
});
