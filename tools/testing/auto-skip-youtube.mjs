import { runScenario } from '../../tests/native/harness.mjs';
import { checkYoutubeAutoSkip, checkYoutubeShieldOff } from '../../tests/native/auto-skip-youtube.mjs';
// Wait for the player directly. Background requests can delay the window load event.
if (process.argv.includes('--shield-off')) await runScenario('youtube-shield-off', checkYoutubeShieldOff, { pageLoadStrategy: 'eager' });
else await runScenario('auto-skip-youtube', checkYoutubeAutoSkip);
