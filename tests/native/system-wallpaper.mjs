import assert from 'node:assert/strict';
import {newTabDriver} from './new-tab-driver.mjs';

// Reads the real desktop of the machine that runs it: it needs a wallpaper (or Wallpaper Engine running).
// A picture or video is drawn in its own element; a Wallpaper Engine scene or web wallpaper plays in a frame.
const loaded = `const f=document.querySelector("#wallpaper-web");if(f&&!document.querySelector("#wallpaper-container").hidden)return {tag:f.tagName,src:f.src};
  const v=document.querySelector("#wallpaper-video"),i=document.querySelector("#wallpaper-image");
  const n=!v.hidden?v:!i.hidden?i:null;if(!n)return null;
  const ok=n.tagName==="VIDEO"?n.readyState>=2:(n.complete&&n.naturalWidth>0);
  return ok?{tag:n.tagName,src:n.currentSrc||n.src}:null`;

export async function checkSystemWallpaper(context){
  const {invoke,until,fixture,script,withWebview,screenshot}=context;
  const {inside,ready}=newTabDriver(context);
  // During a festive season the chosen background stays until the person answers the festive question.
  await invoke('create_tab');await ready();
  const choose=value=>inside(()=>script(`const e=document.querySelector("#wallpaper-enabled");if(!e.checked){e.checked=true;e.dispatchEvent(new Event("change"))}
    const r=document.querySelector('input[name="wallpaper-source"][value="'+arguments[0]+'"]');r.checked=true;r.dispatchEvent(new Event("change"))`,value));

  await choose('system');
  const shown=await inside(()=>until(()=>script(loaded),'the desktop wallpaper is drawn behind the new tab',20000));
  assert.match(shown.src,/^(http:\/\/spark-wallpaper\.localhost|spark-wallpaper:\/\/localhost)\/[0-9a-f]{64}\/\d+(\/__spark_scene\/index\.html)?$/);
  assert.notEqual(await inside(()=>script('return document.querySelector("#wallpaper-source-status").textContent')),'');
  await inside(()=>screenshot('system-wallpaper'));

  // A website cannot load the same address.
  await invoke('create_tab',{url:fixture.origin+'/page/link-target'});
  const refused=await withWebview('/page/link-target',async()=>{
    // A scene's page is not a picture: a script of its player is asked for instead, which loads only when served.
    await script(`window.__wallpaperProbe=null;const done=v=>window.__wallpaperProbe=v;
      const n=arguments[1]==="IFRAME"?document.createElement("script"):new Image();
      n.onload=()=>done("loaded");n.onerror=()=>done("refused");
      n.src=arguments[1]==="IFRAME"?arguments[0].replace(/index\.html$/,"files.js"):arguments[0];
      if(arguments[1]==="IFRAME")document.head.append(n)`,shown.src,shown.tag);
    return until(()=>script('return window.__wallpaperProbe'),'website probe settled');
  });
  assert.equal(refused,'refused','a website must not read the wallpaper');

  // Wallpaper Engine's list, when it is installed: choosing one draws it. The grid is drawn only while the
  // settings panel shows it, so it is used with the panel open.
  await invoke('create_tab');await ready();
  await inside(()=>context.click('#widget-settings'));await inside(()=>context.click('#menu-item-wallpaper'));await inside(()=>context.click('#wallpaper-tab-media'));
  await choose('engine');
  const listed=await inside(()=>until(()=>script('const m=document.querySelector("#wallpaper-engine-message").textContent;const n=document.querySelectorAll(".wallpaper-engine-item:not(:disabled)").length;return n||(/not found|não foi encontrado/i.test(m)?-1:0)'),'Wallpaper Engine list answered',30000));
  if(listed>0){
    // The panel's lists scroll with the custom bars (no native arrows).
    assert.equal(await inside(()=>script('return getComputedStyle(document.querySelector("#wallpaper-engine-items")).scrollbarWidth')),'auto');
    await inside(()=>screenshot('wallpaper-engine-grid'));
    // A video when there is one: it plays through ranges of the file.
    const video=await inside(()=>script('return Boolean(document.querySelector(".wallpaper-engine-item[data-kind=video]"))'));
    await inside(()=>script('(document.querySelector(".wallpaper-engine-item[data-kind=video]")??document.querySelector(".wallpaper-engine-item:not(:disabled)")).click()'));
    const chosen=await inside(()=>until(()=>script(loaded),'the chosen Wallpaper Engine wallpaper is drawn',20000));
    if(video)assert.equal(chosen.tag,'VIDEO');
    await inside(()=>screenshot('wallpaper-engine-choice'));
    // Closing the panel lets the grid's pictures go; opening it again draws them.
    await inside(()=>context.click('#settings-close'));
    await inside(()=>until(()=>script('return document.querySelectorAll(".wallpaper-engine-item").length===0'),'the closed panel empties the grid'));
    await inside(()=>context.click('#widget-settings'));
    await inside(()=>until(()=>script('return document.querySelectorAll(".wallpaper-engine-item").length>0'),'the reopened panel draws the grid again'));
  }
  await inside(()=>context.click('#settings-close'));

  // Back to a file: no file was chosen in this profile, so nothing is drawn.
  await choose('file');
  await inside(()=>until(()=>script('return document.querySelector("#wallpaper-container").hidden'),'the file source draws nothing without a file'));
}
