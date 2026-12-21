import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import assert from 'node:assert/strict';

// Explicit network check with an isolated, signed-out profile. Auto skip stays active with protections off.
export async function checkYoutubeShieldOff({ invoke, withWebview, script, wait, until, click, request, sessionId }) {
  const url = 'https://www.youtube.com/watch?v=WKc0w7t6mzE';
  const { protection } = await invoke('get_site_protection', { url });
  const checkFrames = process.argv.includes('--check-frames');
  const checkedHosts = new Set();
  const frame = id => request('POST', '/session/' + sessionId() + '/frame', { id });
  await invoke('set_auto_skip_ads', { enabled: !checkFrames });
  await invoke('set_site_protection', { url, protection: { ...protection, shieldsUp: false, blockTrackers: false } });
  await invoke('navigate_to', { input: url });
  await withWebview('/watch', async () => {
    await until(() => script('return !!document.querySelector("#movie_player")'), 'YouTube player loaded');
    const observations = [];
    // Allow a full ad break. A run that never reaches the video is inconclusive.
    for (let i = 0; i < 60; i++) {
      await wait(1500);
      observations.push(await script(`
        const video = document.querySelector('#movie_player video');
        return {
          frames: window.frames.length,
          ad: !!document.querySelector('#movie_player.ad-showing'),
          playing: !!video && !video.paused && video.currentTime > 0,
          warning: !!document.querySelector('ytd-enforcement-message-view-model, #movie_player .ytp-error')?.getClientRects().length,
          filtered: !!document.querySelector('#spark-adblock-style') || !!window.__sparkCosmeticSheet ||
            !JSON.parse('{"adPlacements":[1]}').adPlacements
        };
      `));
      if (checkFrames) {
        for (let index = 0; index < observations.at(-1).frames; index++) {
          try {
            await frame(index);
            const row = await script(`return {
              host: location.hostname || location.protocol,
              styled: !!document.getElementById('spark-adblock-style'),
              intercepted: fetch.toString().includes('Blocked by Spark Shield')
            }`);
            checkedHosts.add(row.host);
            assert.equal(row.styled || row.intercepted, false, 'unexpected shield in ' + row.host);
          } catch (error) {
            // The player can remove a frame between counting and selecting it.
            if (!/no such frame|frame detached/i.test(String(error))) throw error;
            console.log('YouTube removed a frame during sampling');
          } finally { await frame(null); }
        }
      }
      if (observations.length >= 8 && observations.slice(-3).every(row => row.playing && !row.ad)) break;
    }
    console.log('YouTube shield off', {
      checkedHosts: [...checkedHosts],
      samples: observations.length,
      adPlaying: observations.filter(row => row.ad && row.playing).length,
      videoPlaying: observations.filter(row => !row.ad && row.playing).length,
      warnings: observations.filter(row => row.warning).length,
    });
    assert.ok(observations.every(row => !row.filtered), 'no Spark filtering on the excluded page');
    assert.ok(observations.every(row => !row.warning), 'no visible player warning');
    assert.ok(observations.slice(-3).every(row => row.playing && !row.ad), 'video playback confirmed');
  });
  if (checkFrames) assert.ok(checkedHosts.size, 'at least one frame was inspected');
  assert.equal((await invoke('get_privacy_stats')).auto_skip_ads_enabled, !checkFrames);
  await click('[data-testid=open-privacy]');
  await withWebview('/privacy-popover.html', () => until(() => script(`
    const skip = document.querySelector('#auto-skip');
    return !document.querySelector('#row-scripts').hidden && !skip.disabled && skip.checked === ${!checkFrames} &&
      !document.querySelector('#site-shields').checked;
  `), 'auto skip stays usable in the site panel with protections off'));
}

// Explicit network check; ad delivery is not deterministic and is never required.
export async function checkYoutubeAutoSkip({ invoke, withWebview, script, wait, directory }) {
  await invoke('set_auto_skip_ads', { enabled: true });
  await invoke('navigate_to', { input: 'https://www.youtube.com/watch?v=WKc0w7t6mzE' });
  const observations = [];
  await withWebview('/watch', async () => {
    await script(`window.fixtureSkipClicks=0;document.addEventListener('click',event=>{
      if(event.target.closest?.('#movie_player button.ytp-ad-skip-button,#movie_player button.ytp-skip-ad-button,#movie_player button.ytp-ad-skip-button-modern'))window.fixtureSkipClicks++;
    },true);document.querySelector('video')?.play().catch(()=>{});`);
    for (let i = 0; i < 10; i++) {
      await wait(2000);
      observations.push(await script(`const p=document.querySelector('#movie_player');return {
        player:!!p,ad:!!p?.classList.contains('ad-showing'),
        skipButtons:p?.querySelectorAll('button.ytp-ad-skip-button,button.ytp-skip-ad-button,button.ytp-ad-skip-button-modern').length??0,
        clicks:window.fixtureSkipClicks??0,controller:typeof window.__sparkSetAutoSkip==='function'};`));
    }
  });
  const outcome = observations.some(o => o.clicks > 0) ? 'skip-observed' : 'no-skippable-ad-observed';
  writeFileSync(resolve(directory, 'artifacts/auto-skip-youtube.json'), JSON.stringify({ outcome, observations }, null, 2));
  console.log('YouTube auto skip:', outcome);
}
