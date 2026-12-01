import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { measure, reporter } from './fingerprint-fixture.mjs';

const PATH = '/page/fingerprint';
// Frames whose window the page itself can reach, which is what lets it borrow their functions.
const REACHABLE = ['url', 'srcdoc', 'blob', 'blank', 'blankLater'];
// Frames that only the frame itself can read: another origin, or an origin of their own.
const SEPARATE = ['cross', 'sandboxed', 'data'];

/** The fingerprinting protection in every kind of frame, with and without a site exception. */
export async function checkFingerprintFrames({ invoke, until, fixture, script, withWebview, directory }) {
  const port = new URL(fixture.origin).port;
  const report = {};

  async function inspect(step) {
    await invoke('create_tab', { url: `${fixture.origin}${PATH}?step=${step}` });
    return withWebview(`${PATH}?step=${step}`, async () => {
      await script(`
        const [reporterOf, cross] = arguments;
        window.sparkSeen = {};
        addEventListener('message', event => { if (event.data?.sparkMeasure) window.sparkSeen[event.data.sparkMeasure] = event.data.seen; });
        const add = set => { const frame = document.createElement('iframe'); set(frame); document.body.append(frame); return frame; };
        const loaded = (name, set) => { const frame = add(set); frame.addEventListener('load', () => { window.sparkSeen[name] = (${measure})(frame.contentWindow); }); };
        // A blank frame, read in the task that creates it and again later.
        const blank = add(() => {});
        window.sparkSeen.blank = (${measure})(blank.contentWindow);
        setTimeout(() => { window.sparkSeen.blankLater = (${measure})(blank.contentWindow); }, 500);
        loaded('url', frame => { frame.src = '/page/link-target?frame=fingerprint'; });
        loaded('srcdoc', frame => { frame.srcdoc = '<p>frame</p>'; });
        loaded('blob', frame => { frame.src = URL.createObjectURL(new Blob(['<p>frame</p>'], { type: 'text/html' })); });
        add(frame => { frame.src = cross; });
        add(frame => { frame.sandbox = 'allow-scripts'; frame.srcdoc = '<script>' + reporterOf.sandboxed + '</' + 'script>'; });
        add(frame => { frame.src = 'data:text/html,' + encodeURIComponent('<script>' + reporterOf.data + '</' + 'script>'); });
        window.sparkSeen.top = (${measure})(window);`,
      { sandboxed: reporter('sandboxed'), data: reporter('data') }, `http://localhost:${port}/page/fingerprint-frame`);
      const names = ['top', ...REACHABLE, ...SEPARATE];
      await until(() => script('return arguments[0].every(name => window.sparkSeen[name])', names), `${step}: every frame measured`);
      return script('return window.sparkSeen');
    });
  }

  const isProtected = seen => seen.canvas && seen.webgl && seen.audio !== false && seen.cores === 4;
  const isUntouched = seen => !seen.canvas && !seen.webgl && !seen.audio;
  const save = () => writeFileSync(resolve(directory, 'artifacts/fingerprint-frames.json'), JSON.stringify(report, null, 2));
  const failing = (seen, names, check) => names.filter(name => !check(seen[name]));

  report.protected = await inspect('protected');
  save();
  assert.deepEqual(failing(report.protected, ['top', ...REACHABLE, ...SEPARATE], isProtected), [], 'documents without the protection');

  // An exception for the site also covers the frames that belong to it.
  await invoke('set_site_protection', { url: fixture.origin, protection: { blockFingerprinting: false } });
  report.excepted = await inspect('excepted');
  save();
  assert.deepEqual(failing(report.excepted, ['top', ...REACHABLE], isUntouched), [], 'documents of an excepted site that were still changed');
  // A frame of another site follows its own site, and one without an origin of its own stays protected.
  assert.deepEqual(failing(report.excepted, SEPARATE, isProtected), [], 'documents the exception must not cover');
}
