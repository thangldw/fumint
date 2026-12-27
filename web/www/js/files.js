// Opening and saving files. Everything happens in memory; nothing is uploaded.

export const MAX_FILE = 10 * 1024 * 1024;

async function inflate(bytes, limit) {
  const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader();
  const chunks = [];
  for (let size = 0; ;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > limit) { reader.cancel(); throw new Error('too-large'); }
    chunks.push(value);
  }
  return new Uint8Array(await new Blob(chunks).arrayBuffer());
}

/** One entry of a zip archive, or null. */
export async function unzip(bytes, name) {
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let eocd = bytes.length - 22;
  while (eocd >= 0 && v.getUint32(eocd, true) !== 0x06054b50) eocd--;
  if (eocd < 0) throw new Error('bad-file');
  let at = v.getUint32(eocd + 16, true);
  for (let n = v.getUint16(eocd + 10, true); n > 0; n--) {
    if (v.getUint32(at, true) !== 0x02014b50) throw new Error('bad-file');
    const method = v.getUint16(at + 10, true), size = v.getUint32(at + 20, true), len = v.getUint16(at + 28, true);
    if (new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + len)) === name) {
      const head = v.getUint32(at + 42, true);
      const from = head + 30 + v.getUint16(head + 26, true) + v.getUint16(head + 28, true);
      const data = bytes.subarray(from, from + size);
      return method === 0 ? data : inflate(data, MAX_FILE * 5);
    }
    at += 46 + len + v.getUint16(at + 30, true) + v.getUint16(at + 32, true);
  }
  return null;
}

const ENTITIES = { lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" };

/** Paragraph text of word/document.xml. Deleted text and field codes are other elements (w:delText, w:instrText). */
export function wordText(xml) {
  let out = '';
  for (const m of xml.matchAll(/<w:t(?:\s[^>]*)?>([^<]*)<\/w:t>|<w:(?:tab|br|cr)(?:\s[^>]*)?\/>|<\/w:p>/g)) {
    if (m[1] !== undefined) {
      out += m[1].replace(/&(?:#x([\da-f]+)|#(\d+)|(\w+));/gi, (all, hex, dec, named) =>
        hex ? String.fromCodePoint(parseInt(hex, 16)) : dec ? String.fromCodePoint(+dec) : ENTITIES[named] ?? all);
    } else out += m[0].startsWith('<w:tab') ? '\t' : '\n';
  }
  return out.replace(/\n+$/, '');
}

/** `{title, text, md}` of a .txt, .md or .docx file. */
export async function readFile(file) {
  if (file.size > MAX_FILE) throw new Error('too-large');
  const title = file.name.replace(/\.[^.]+$/, '');
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (/\.docx$/i.test(file.name)) {
    const xml = await unzip(bytes, 'word/document.xml');
    if (!xml) throw new Error('bad-file');
    return { title, text: wordText(new TextDecoder().decode(xml)), md: false };
  }
  const utf16 = bytes[0] === 0xff && bytes[1] === 0xfe ? 'utf-16le' : bytes[0] === 0xfe && bytes[1] === 0xff ? 'utf-16be' : '';
  let text;
  try { text = new TextDecoder(utf16 || 'utf-8', { fatal: true }).decode(bytes); } catch { throw new Error('bad-file'); }
  if (text.includes('\0')) throw new Error('bad-file');
  return { title, text: text.replace(/\r\n?/g, '\n'), md: /\.(md|markdown)$/i.test(file.name) };
}

export function download(name, text, type = 'text/plain') {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([text], { type: `${type};charset=utf-8` }));
  a.download = name.replace(/[\\/:*?"<>|\u0000-\u001f]+/g, ' ').trim() || 'fumint.txt';
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
}
