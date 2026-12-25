const TABLE = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let i = 0; i < 8; i++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n;
});
const checksum = (bytes: Uint8Array) => ~bytes.reduce((crc, byte) => TABLE[(crc ^ byte) & 255]! ^ (crc >>> 8), ~0) >>> 0;

/** Numbers as a zip file wants them: two or four bytes each, the lowest first. */
function record(...fields: [size: 2 | 4, value: number][]) {
  const view = new DataView(new ArrayBuffer(fields.reduce((sum, [size]) => sum + size, 0)));
  let at = 0;
  for (const [size, value] of fields) {
    if (size === 2) view.setUint16(at, value, true);
    else view.setUint32(at, value, true);
    at += size;
  }
  return new Uint8Array(view.buffer);
}

/** Several text files as one. Not compressed, because they are small. */
export function zip(files: { path: string; text: string }[]): Blob {
  const parts: Uint8Array<ArrayBuffer>[] = [];
  const list: Uint8Array<ArrayBuffer>[] = [];
  const size = (all: Uint8Array[]) => all.reduce((sum, part) => sum + part.length, 0);
  const JANUARY_1980 = 0x21;
  const UTF8 = 0x800;
  for (const { path, text } of files) {
    const [name, data] = [path, text].map((s) => new TextEncoder().encode(s)) as [Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>];
    const at = size(parts);
    const about = [[2, 20], [2, UTF8], [2, 0], [2, 0], [2, JANUARY_1980], [4, checksum(data)], [4, data.length], [4, data.length], [2, name.length], [2, 0]] as [2 | 4, number][];
    parts.push(record([4, 0x04034b50], ...about), name, data);
    list.push(record([4, 0x02014b50], [2, 20], ...about, [2, 0], [2, 0], [2, 0], [4, 0], [4, at]), name);
  }
  const end = record([4, 0x06054b50], [2, 0], [2, 0], [2, files.length], [2, files.length], [4, size(list)], [4, size(parts)], [2, 0]);
  return new Blob([...parts, ...list, end], { type: "application/zip" });
}
