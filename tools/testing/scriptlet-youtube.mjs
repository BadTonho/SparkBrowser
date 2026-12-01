import { runScenario } from '../../tests/native/harness.mjs';
import { checkScriptletYoutube } from '../../tests/native/scriptlet-youtube.mjs';

await runScenario('scriptlet-youtube', checkScriptletYoutube);
