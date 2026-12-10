import assert from 'node:assert/strict';

// The Spotify card finds playback on its own (an open.spotify.com tab or the desktop app); it has
// no Client ID or sign-in. The isolated test app has neither source, so the card must show its
// "nothing playing" hint, keep its controls hidden, and still follow its settings and layout.
// Rendering of real playback is covered by tests/new-tab-widgets.test.mjs.
export async function checkSpotifyWidget(context,{inside}){
  const {script,until,click,resizeWindow}=context;
  const checked=(id,value)=>inside(()=>script('const n=document.getElementById(arguments[0]);n.checked=arguments[1];n.dispatchEvent(new Event("change"))',id,value));
  await inside(()=>click('#widget-settings'));
  await inside(()=>click('#menu-item-spotify'));
  assert.equal(await inside(()=>script('return document.getElementById("spotify-client-id")===null&&document.getElementById("spotify-connect")===null')),true,'no Client ID or sign-in is asked for');
  await checked('spotify-enabled',true);
  await inside(()=>until(()=>script('return !document.querySelector("#spotify-options").hidden'),'Spotify settings enabled'));
  await inside(()=>until(()=>script('return !document.querySelector("#spotify-widget").hidden'),'Spotify card shown'));
  await inside(()=>until(()=>script('return document.querySelector("#spotify-status").textContent.trim().length>0'),'Spotify nothing-playing hint'));
  assert.equal(await inside(()=>script('return document.querySelector("#spotify-content").hidden&&document.querySelector("#spotify-controls").hidden')),true,'no playback without a source');
  // The thumbnail choice applies to the card at once.
  await inside(()=>script('const n=document.querySelector("#spotify-thumb");n.value="cover";n.dispatchEvent(new Event("change"))'));
  await inside(()=>until(()=>script('return document.querySelector("#spotify-widget").getAttribute("data-thumb")==="cover"'),'Spotify cover thumbnail'));
  await inside(()=>script('const n=document.querySelector("#spotify-thumb");n.value="small";n.dispatchEvent(new Event("change"))'));
  await inside(()=>until(()=>script('return document.querySelector("#spotify-widget").getAttribute("data-thumb")==="small"'),'Spotify small thumbnail'));
  // The sidebar option shows its example while it is on.
  await checked('spotify-sidebar',true);
  await inside(()=>until(()=>script('return !document.querySelector("#spotify-sidebar-example").hidden'),'Spotify sidebar example shown'));
  await checked('spotify-sidebar',false);
  await inside(()=>until(()=>script('return document.querySelector("#spotify-sidebar-example").hidden'),'Spotify sidebar example hidden'));
  await inside(()=>click('#settings-close'));
  await inside(()=>click('#widget-settings'));
  await inside(()=>click('#menu-item-weather'));
  await checked('weather-enabled',true);
  await inside(()=>click('#settings-close'));
  await inside(()=>until(()=>script('return !document.querySelector("#weather-widget").hidden'),'Weather enabled above Spotify'));
  assert.equal(await inside(()=>script('return document.querySelector("#weather-widget").getBoundingClientRect().bottom<=document.querySelector("#spotify-widget").getBoundingClientRect().top')),true);
  await inside(()=>context.screenshot('spotify-widget'));
  await resizeWindow(680,600);
  await inside(async()=>{
    assert.equal(await script('return document.documentElement.scrollWidth<=innerWidth'),true);
    assert.equal(await script('return document.querySelector("#spotify-widget").getBoundingClientRect().bottom<=document.querySelector("#gmail-widget").getBoundingClientRect().top||document.querySelector("#gmail-widget").hidden'),true);
  });
  await resizeWindow(1440,1000);
  await inside(()=>click('#widget-settings'));
  await inside(()=>click('#menu-item-spotify'));
  await checked('spotify-enabled',false);
  await inside(()=>until(()=>script('return document.querySelector("#spotify-widget").hidden'),'Spotify disabled'));
  await inside(()=>click('#settings-close'));
}
