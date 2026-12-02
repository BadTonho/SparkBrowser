import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

export function executableWithIcon(png) {
  // A PE32+ image with one .rsrc section and no executable code.
  const sectionSize = Math.ceil((0xe0 + png.length) / 0x200) * 0x200;
  const bytes = Buffer.alloc(0x200 + sectionSize);
  const u16 = (offset, value) => bytes.writeUInt16LE(value, offset);
  const u32 = (offset, value) => bytes.writeUInt32LE(value, offset);
  bytes.write('MZ');
  u32(0x3c, 0x80);
  bytes.write('PE\0\0', 0x80);
  u16(0x84, 0x8664);
  u16(0x86, 1);
  u16(0x94, 0xf0);
  u16(0x96, 2);
  const optional = 0x98;
  u16(optional, 0x20b);
  u32(optional + 32, 0x1000);
  u32(optional + 36, 0x200);
  u32(optional + 56, Math.ceil((0x1000 + sectionSize) / 0x1000) * 0x1000);
  u32(optional + 60, 0x200);
  u32(optional + 108, 16);
  u32(optional + 128, 0x1000);
  u32(optional + 132, sectionSize);
  const section = optional + 0xf0;
  bytes.write('.rsrc', section);
  u32(section + 8, sectionSize);
  u32(section + 12, 0x1000);
  u32(section + 16, sectionSize);
  u32(section + 20, 0x200);
  u32(section + 36, 0x40000040);

  const resource = 0x200;
  const directory = (offset, entries) => {
    u16(resource + offset + 14, entries.length);
    for (const [index, [id, target, childDirectory]] of entries.entries()) {
      u32(resource + offset + 16 + index * 8, id);
      u32(resource + offset + 20 + index * 8, target + (childDirectory ? 0x80000000 : 0));
    }
  };
  directory(0, [[3, 0x20, true], [14, 0x60, true]]);
  directory(0x20, [[1, 0x40, true]]);
  directory(0x40, [[1033, 0xa0, false]]);
  directory(0x60, [[1, 0x80, true]]);
  directory(0x80, [[1033, 0xb0, false]]);
  u32(resource + 0xa0, 0x10e0);
  u32(resource + 0xa4, png.length);
  u32(resource + 0xb0, 0x10c0);
  u32(resource + 0xb4, 20);
  const group = resource + 0xc0;
  u16(group + 2, 1);
  u16(group + 4, 1);
  bytes[group + 6] = png.readUInt32BE(16);
  bytes[group + 7] = png.readUInt32BE(20);
  u16(group + 10, 1);
  u16(group + 12, 32);
  u32(group + 14, png.length);
  u16(group + 18, 1);
  png.copy(bytes, resource + 0xe0);
  return bytes;
}

export function previewPdf() {
  const stream = '0.12 0.42 0.72 rg 0 0 150 200 re f\n';
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 150 200] /Contents 4 0 R >>',
    `<< /Length ${stream.length} >>\nstream\n${stream}endstream`,
  ];
  let data = '%PDF-1.4\n';
  const positions = objects.map((body, index) => {
    const offset = data.length;
    data += `${index + 1} 0 obj\n${body}\nendobj\n`;
    return offset;
  });
  const xref = data.length;
  data += 'xref\n0 5\n0000000000 65535 f \n';
  for (const offset of positions) data += `${String(offset).padStart(10, '0')} 00000 n \n`;
  return Buffer.from(data + `trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`);
}

export function previewMedia(mediaDirectory) {
  const toolAvailable = name => spawnSync(name, ['-v'], { windowsHide: true, timeout: 3_000 }).status === 0;
  const hasPdf = toolAvailable('pdftoppm');
  const hasVideo = spawnSync('ffmpeg', ['-version'], { windowsHide: true, timeout: 3_000 }).status === 0;
  let mp4 = Buffer.from('\0\0\0\x0cftypmp42', 'binary');
  if (hasVideo) {
    // Fragmentation is deliberately disabled. The output is seekable and moov follows mdat.
    const generated = spawnSync('ffmpeg', [
      '-hide_banner', '-loglevel', 'error', '-f', 'lavfi', '-i', 'color=c=blue:s=160x100:r=2:d=1',
      '-c:v', 'mpeg4', '-y', 'preview.mp4',
    ], { cwd: mediaDirectory, windowsHide: true, timeout: 5_000 });
    if (generated.status !== 0) throw new Error(`Could not generate MP4 fixture: ${generated.stderr}`);
    mp4 = readFileSync(join(mediaDirectory, 'preview.mp4'));
    if (mp4.indexOf('moov') <= mp4.indexOf('mdat') || mp4.indexOf('mdat') < 0) {
      throw new Error('MP4 fixture must have metadata after media data');
    }
  }
  return { pdf: previewPdf(), mp4, hasPdf, hasVideo };
}
