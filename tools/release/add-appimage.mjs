// Adds the Linux AppImage of a release to its updater.json, so the AppImage can update itself.
// Usage: node tools/release/add-appimage.mjs <tag> <folder with updater.json and the AppImage>
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { addAppImage, appImageName, parseTag } from './shared.mjs';

const [tag, folder] = process.argv.slice(2);
if (!tag || !folder) throw new Error('Usage: node tools/release/add-appimage.mjs <tag> <folder>');
const { version } = parseTag(tag);
const manifestPath = resolve(folder, 'updater.json');
const appImage = resolve(folder, appImageName(version));
for (const path of [manifestPath, appImage, appImage + '.sig']) {
  if (!existsSync(path)) throw new Error(`Missing ${path}: the release would ship without a self-updating AppImage.`);
}
const manifest = addAppImage(JSON.parse(readFileSync(manifestPath, 'utf8')), tag, appImageName(version), readFileSync(appImage + '.sig', 'utf8'));
writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n');
console.log(`Added ${appImageName(version)} to ${manifestPath}`);
