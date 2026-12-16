import { parseTag, synchronizeVersion } from './shared.mjs';
import { refreshLumen } from './refresh-lumen.mjs';
const tag = process.argv[2];
if (!tag || process.argv.length !== 3) throw new Error('Usage: npm run release:version -- vX.Y.Z[-beta.N]');
parseTag(tag);
refreshLumen();
console.log(`Application versions synchronized to ${synchronizeVersion('.', tag)}. Review, commit and create the matching tag locally.`);
