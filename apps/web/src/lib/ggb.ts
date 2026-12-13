/**
 * Minimal reader for GeoGebra `.ggb` files, which are ordinary ZIP archives. Only `geogebra.xml` is
 * extracted; everything is bounded so a hostile archive cannot exhaust memory (zip-bomb safe).
 */
export const MAX_XML_BYTES = 16 * 1024 * 1024;

export class GgbError extends Error {}

const u16 = (v: DataView, o: number) => v.getUint16(o, true);
const u32 = (v: DataView, o: number) => v.getUint32(o, true);

export async function readGeogebraXml(buffer: ArrayBuffer): Promise<string> {
  const view = new DataView(buffer);
  const bytes = new Uint8Array(buffer);
  // The end-of-central-directory record sits within the last 64 KiB + 22 bytes.
  let eocd = -1;
  for (let i = buffer.byteLength - 22; i >= Math.max(0, buffer.byteLength - 22 - 65535); i--) {
    if (u32(view, i) === 0x06054b50) { eocd = i; break; }
  }
  if (eocd < 0) throw new GgbError('Not a ZIP archive (no central directory found)');
  const count = u16(view, eocd + 10);
  let offset = u32(view, eocd + 16);
  const decoder = new TextDecoder();
  for (let n = 0; n < count; n++) {
    if (offset + 46 > buffer.byteLength || u32(view, offset) !== 0x02014b50) throw new GgbError('Corrupt ZIP central directory');
    const flags = u16(view, offset + 8);
    const method = u16(view, offset + 10);
    const compressedSize = u32(view, offset + 20);
    const size = u32(view, offset + 24);
    const nameLength = u16(view, offset + 28);
    const extraLength = u16(view, offset + 30);
    const commentLength = u16(view, offset + 32);
    const localOffset = u32(view, offset + 42);
    const name = decoder.decode(bytes.subarray(offset + 46, offset + 46 + nameLength));
    offset += 46 + nameLength + extraLength + commentLength;
    if (name !== 'geogebra.xml') continue;

    if (flags & 1) throw new GgbError('Encrypted GeoGebra files are not supported');
    if (size > MAX_XML_BYTES) throw new GgbError(`geogebra.xml is larger than ${MAX_XML_BYTES / (1024 * 1024)} MiB`);
    if (localOffset + 30 > buffer.byteLength || u32(view, localOffset) !== 0x04034b50) throw new GgbError('Corrupt ZIP entry');
    const start = localOffset + 30 + u16(view, localOffset + 26) + u16(view, localOffset + 28);
    if (start + compressedSize > buffer.byteLength) throw new GgbError('Truncated ZIP entry');
    const data = bytes.subarray(start, start + compressedSize);
    if (method === 0) return decoder.decode(data);
    if (method !== 8) throw new GgbError(`Unsupported ZIP compression method ${method}`);
    return decoder.decode(await inflate(data));
  }
  throw new GgbError('The archive has no geogebra.xml (is it a GeoGebra file?)');
}

async function inflate(data: Uint8Array): Promise<Uint8Array> {
  const stream = new Blob([data as BlobPart]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  const reader = stream.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > MAX_XML_BYTES) { await reader.cancel(); throw new GgbError('geogebra.xml expands beyond the import limit'); }
    chunks.push(value);
  }
  const out = new Uint8Array(total);
  let at = 0;
  for (const chunk of chunks) { out.set(chunk, at); at += chunk.byteLength; }
  return out;
}

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(data: Uint8Array): number {
  let c = 0xffffffff;
  for (let i = 0; i < data.length; i++) c = CRC_TABLE[(c ^ data[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** Packs `geogebra.xml` into a `.ggb` archive: a ZIP with one stored (uncompressed) entry. */
export function writeGgb(xml: string): Uint8Array {
  const name = new TextEncoder().encode('geogebra.xml');
  const data = new TextEncoder().encode(xml);
  const crc = crc32(data);
  const local = new Uint8Array(30 + name.length);
  const lv = new DataView(local.buffer);
  lv.setUint32(0, 0x04034b50, true); lv.setUint16(4, 20, true); lv.setUint16(6, 0x0800, true);
  lv.setUint32(14, crc, true); lv.setUint32(18, data.length, true); lv.setUint32(22, data.length, true);
  lv.setUint16(26, name.length, true);
  local.set(name, 30);
  const central = new Uint8Array(46 + name.length);
  const cv = new DataView(central.buffer);
  cv.setUint32(0, 0x02014b50, true); cv.setUint16(4, 20, true); cv.setUint16(6, 20, true); cv.setUint16(8, 0x0800, true);
  cv.setUint32(16, crc, true); cv.setUint32(20, data.length, true); cv.setUint32(24, data.length, true);
  cv.setUint16(28, name.length, true);
  central.set(name, 46);
  const end = new Uint8Array(22);
  const ev = new DataView(end.buffer);
  ev.setUint32(0, 0x06054b50, true); ev.setUint16(8, 1, true); ev.setUint16(10, 1, true);
  ev.setUint32(12, central.length, true); ev.setUint32(16, local.length + data.length, true);
  const out = new Uint8Array(local.length + data.length + central.length + end.length);
  out.set(local, 0); out.set(data, local.length); out.set(central, local.length + data.length); out.set(end, local.length + data.length + central.length);
  return out;
}
