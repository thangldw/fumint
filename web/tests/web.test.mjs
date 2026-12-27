// Run with: node --test web/tests/web.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { deflateRawSync } from 'node:zlib';
import * as T from '../www/js/text.js';
import { readFile, wordText } from '../www/js/files.js';
import * as AI from '../www/js/ai.js';

const lint = (start16, end16, text, extra = {}) => ({ start16, end16, text, rule: 'r', lang: 'vi', kind: 'Typo', severity: 'warning', suggestions: [{ kind: 'replace', text: 'X' }], ...extra });

test('changedRange finds the edit and keeps surrogate pairs whole', () => {
  assert.deepEqual(T.changedRange('abcd', 'abXcd'), { start: 2, end: 2, text: 'X' });
  assert.deepEqual(T.changedRange('aa', 'aaa'), { start: 2, end: 2, text: 'a' });
  for (const [a, b] of [['😀', '😁'], ['x😀y', 'x😁y'], ['', 'a'], ['a', ''], ['😀😀', '😀']]) {
    const r = T.changedRange(a, b);
    assert.equal(a.slice(0, r.start) + r.text + a.slice(r.end), b);
    assert.ok(r.text.isWellFormed());
  }
});

test('findings follow the text through an edit', () => {
  const l = [lint(0, 3, 'cuả'), lint(8, 10, 'ko')];
  const moved = T.shiftLints(l, 'cuả tôi ko', 'cuả của tôi ko');
  assert.deepEqual(moved.map((x) => [x.start16, x.end16]), [[0, 3], [12, 14]]);
  assert.deepEqual(T.shiftLints(l, 'cuả tôi ko', 'cuảa tôi ko').map((x) => x.text), ['ko'], 'typing on at the end of a word drops its finding');
  assert.deepEqual(T.shiftLints(l, 'cuả tôi ko', 'của tôi ko').map((x) => x.text), ['ko']);
});

test('fixAll applies certain fixes only, without overlaps', () => {
  const { text, count } = T.fixAll('aa bb cc dd', [
    lint(0, 2, 'aa'), lint(1, 4, 'a b'), lint(6, 8, 'cc', { severity: 'info' }),
    lint(9, 11, 'dd', { lang: 'en', kind: 'Spelling', suggestions: [{ kind: 'replace', text: '1' }, { kind: 'replace', text: '2' }] }),
  ]);
  assert.equal(count, 1);
  assert.equal(text, 'aXb cc dd');
  assert.equal(T.fixAll('ab', [lint(0, 1, 'a', { suggestions: [{ kind: 'insert_after', text: '!' }] }), lint(1, 2, 'b', { suggestions: [{ kind: 'remove', text: '' }] })]).text, 'a!');
});

test('languages, groups, search folding, statistics', () => {
  assert.equal(T.guessLang('資料を送る'), 'ja');
  assert.equal(T.guessLang('I will send the report today'), 'en');
  assert.equal(T.guessLang('Tôi gửi báo cáo'), 'vi');
  assert.equal(T.needsFull('Xin chào', 'auto'), false);
  assert.equal(T.groupOf({ kind: 'Typo', severity: 'warning' }), 'spelling');
  assert.equal(T.groupOf({ kind: 'Typo', severity: 'info' }), 'style');
  assert.equal(T.groupOf({ kind: 'Punctuation', severity: 'warning' }), 'grammar');
  assert.equal(T.fold('Đấu Câu'), 'dau cau');
  assert.deepEqual(T.stats('Xin chào - 日本'), { cjk: 2, words: 2, chars: 13, minutes: 1 });
  assert.equal(T.stats('').minutes, 0);
});

test('wordDiff rebuilds both sides', () => {
  for (const [a, b] of [['Tôi sữa chữa xe', 'Tôi sửa chữa xe máy'], ['以外と早い', '意外と早い'], ['', 'a'], ['a b', '']]) {
    const d = T.wordDiff(a, b);
    assert.equal(d.filter((p) => p.op !== 'ins').map((p) => p.text).join(''), a);
    assert.equal(d.filter((p) => p.op !== 'del').map((p) => p.text).join(''), b);
  }
});

test('paragraphAt', () => {
  assert.deepEqual(T.paragraphAt('ab\ncd\nef', 4), [3, 5]);
  assert.deepEqual(T.paragraphAt('ab\n', 3), [3, 3]);
  assert.deepEqual(T.paragraphAt('ab', 0), [0, 2]);
});

function zip(name, content) {
  const n = Buffer.from(name), data = deflateRawSync(Buffer.from(content));
  const local = Buffer.alloc(30); local.writeUInt32LE(0x04034b50, 0); local.writeUInt16LE(8, 8); local.writeUInt16LE(n.length, 26);
  const central = Buffer.alloc(46); central.writeUInt32LE(0x02014b50, 0); central.writeUInt16LE(8, 10); central.writeUInt32LE(data.length, 20); central.writeUInt16LE(n.length, 28);
  const end = Buffer.alloc(22); end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(1, 10); end.writeUInt32LE(30 + n.length + data.length, 16);
  return Buffer.concat([local, n, data, central, n, end]);
}

test('opens Word, text and Markdown files, refuses binaries', async () => {
  const xml = '<w:p><w:r><w:t xml:space="preserve">Xin </w:t></w:r><w:r><w:t>chào &amp; h&#7865;n</w:t></w:r><w:del><w:r><w:delText>cũ</w:delText></w:r></w:del></w:p><w:p><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t></w:r></w:p>';
  assert.equal(wordText(xml), 'Xin chào & hẹn\na\tb');
  const doc = await readFile(new File([zip('word/document.xml', xml)], 'Thư.docx'));
  assert.deepEqual(doc, { title: 'Thư', text: 'Xin chào & hẹn\na\tb', md: false });
  assert.deepEqual(await readFile(new File(['\ufeff# a\r\nb'], 'x.md')), { title: 'x', text: '# a\nb', md: true });
  await assert.rejects(readFile(new File([new Uint8Array([0xff, 0xd8, 0, 1])], 'x.txt')), /bad-file/);
  await assert.rejects(readFile(new File(['not a zip'], 'x.docx')), /bad-file/);
});

test('the model must be on this machine', () => {
  assert.equal(AI.localEndpoint('http://127.0.0.1:11434/v1/'), 'http://127.0.0.1:11434/v1');
  assert.equal(AI.localEndpoint('http://localhost:1234/v1'), 'http://localhost:1234/v1');
  for (const bad of ['https://api.example.com/v1', 'http://127.0.0.1.evil.com/v1', 'http://127.0.0.1@evil.com/', 'http://192.168.1.2/v1', 'x'])
    assert.equal(AI.localEndpoint(bad), null, bad);
});

test('model answers are cleaned and checked', () => {
  assert.equal(AI.clean('<think>hm</think>\n```text\nxin chào\n```'), 'xin chào');
  assert.ok(AI.onlyDiacritics('hom nay troi dep', 'hôm nay trời đẹp'));
  assert.ok(!AI.onlyDiacritics('hom nay', 'hôm nay nhé'));
  for (const style of AI.STYLES) for (const lang of ['vi', 'ja', 'en']) assert.ok(!AI.prompt(style, lang).includes('undefined'));
});
