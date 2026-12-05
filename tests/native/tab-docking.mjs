import assert from 'node:assert/strict';
import { withScenarioDatabase } from './persistence/database.mjs';
import { inspectDragWindows } from './tab-drag-window.mjs';
import { checkDragCard } from './tab-drag-card.mjs';
import { previewMeasurements, checkUnloadedCompanion } from './tab-docking-preview.mjs';
import { createNativePointerSender } from './native-pointer.mjs';

export async function checkTabDocking(context) {
  const { invoke, until, fixture, script, click, request, sessionId, restart, resizeWindow, wait } = context;
  const focusTestWindow = () => until(() => context.focusWindow().then(() => true, () => false), 'native test window receives foreground focus');
  await invoke('navigate_to', { input: fixture.origin + '/page/dock-a' });
  await until(() => fixture.reports.has('dock-a'), 'first docking page');
  const a = (await invoke('get_tabs')).tabs.find(t => t.is_active);
  await checkDragCard(context, a);
  const b = (await invoke('create_tab', { url: fixture.origin + '/page/dock-b' })).tabs.find(t => t.is_active);
  await until(() => fixture.reports.has('dock-b'), 'second docking page');
  fixture.commands.set('dock-b', 'spa');
  await until(async () => (await invoke('get_tabs')).tabs.find(t => t.id === b.id).navigation.can_go_back, 'docking history');
  const c = (await invoke('create_tab', { url: fixture.origin + '/page/dock-c' })).tabs.find(t => t.is_active);
  await until(() => fixture.reports.has('dock-c'), 'third docking page');
  await invoke('switch_tab', { tabId: a.id });
  await until(() => script('return document.querySelector(".omnibox-input").value.endsWith("/page/dock-a")'), 'shell docking selection');
  await wait(250);
  const order = (await invoke('get_tabs')).tabs.map(t => t.id);
  const anchors = new Map(['dock-a','dock-b','dock-c'].map(name=>[name,fixture.reports.get(name).scrollAnchor]));
  const scrolls = new Map(['dock-a','dock-b','dock-c'].map(name=>[name,fixture.reports.get(name).scroll]));
  await script(`window.dockingEvents=[];for(const type of ['pointerdown','pointerup','pointercancel','lostpointercapture','blur'])window.addEventListener(type,event=>{window.dockingEvents.push([type,event.clientX,event.clientY,event.pointerId]);if(window.dockingEvents.length>24)window.dockingEvents.shift();},true);`);
  const nativePointer = process.platform === 'win32' ? createNativePointerSender(context.directory) : null;
  if (nativePointer) context.ownCleanup(() => nativePointer([{ type: 'pointerUp', button: 0 }]));
  const pointer = async actions => nativePointer ? nativePointer(actions) : request('POST', `/session/${sessionId()}/actions`, { actions: [{ type: 'pointer', id: 'dock-mouse', parameters: { pointerType: 'mouse' }, actions }] });
  const box = () => script('const r=document.querySelector(".viewport-frame").getBoundingClientRect();return {left:r.left,top:r.top,width:r.width,height:r.height}');
  const measurements = previewMeasurements(context, box);
  const point = id => script('const tab=document.querySelector(`[data-tab-id="${arguments[0]}"]`);tab.scrollIntoView({block:"nearest",inline:"nearest"});const r=tab.querySelector(".tab-title").getBoundingClientRect();return {x:Math.round(r.left+Math.min(25,r.width/2)),y:Math.round(r.top+r.height/2)}', id);
  const up = () => pointer([{ type: 'pointerUp', button: 0 }]);
  const holdAtEdge = async (id, side, viaTabId, returnToCenter = false) => {
    await focusTestWindow();
    const p=await point(id),r=await box();
    // Keep the crossing in one W3C action sequence: EdgeDriver can release
    // native capture between separate actions requests targeting child WebViews.
    const via=viaTabId?await point(viaTabId):null;
    await pointer([{type:'pointerMove',duration:0,...p},{type:'pointerDown',button:0},
      {type:'pointerMove',duration:60,x:p.x+8,y:p.y},
      ...(via?[{type:'pointerMove',duration:180,...via}]:[]),
      {type:'pointerMove',duration:180,x:Math.round(r.left+r.width/2),y:Math.round(r.top+r.height/2)},
      ...(side?[{type:'pointerMove',duration:180,x:Math.round(side==='left'?r.left+12:r.left+r.width-12),y:Math.round(r.top+r.height/2)}]:[]),
      ...(returnToCenter ? [{type:'pause',duration:600},{type:'pointerMove',duration:180,x:Math.round(r.left+r.width/2),y:Math.round(r.top+r.height/2)}] : [])]);
  };
  const checkPreview = async () => {
    if (process.platform === 'win32') {
      let windows;
      try { windows=await until(async()=>{const all=await inspectDragWindows();return all.some(w=>w.title==='Spark split preview' && w.visible)?all:null;},'preview window visible'); }
      catch(error){console.log('Drag diagnostics',await script('return {events:window.dockingEvents,focus:document.hasFocus(),drag:document.querySelector(".is-dragging")?.dataset.tabId,error:document.querySelector("[role=alert]")?.textContent}'));console.log('Native windows',await inspectDragWindows());throw error;}
      const preview=windows.find(w=>w.title==='Spark split preview');
      assert.equal(preview.owner,true);assert.equal(preview.foreground,false);
      const main=windows.find(window=>window.main);
      assert.ok(Math.abs(preview.width-main.clientWidth)<=2 && Math.abs(preview.height-main.clientHeight)<=2,'transparent surface covers main client');
      assert.ok(Math.abs(preview.left-main.clientLeft)<=2 && Math.abs(preview.top-main.clientTop)<=2,'preview aligns with main client');
    }
  };
  const dock = async (id, side, companion, ratio = 0.65) => {
    await holdAtEdge(id, side); await checkPreview();
    const width = await measurements.companion(companion, side, ratio);
    const tracking = await measurements.track(companion);
    await up();
    try { await until(async () => (await invoke('get_tabs')).split_layout?.[side + '_tab_id'] === id, 'docked ' + side); }
    catch(error){console.log('Drop diagnostics',await script('return {events:window.dockingEvents,focus:document.hasFocus(),error:document.querySelector("[role=alert]")?.textContent}'));throw error;}
    await measurements.continuous(companion, width, tracking);
  };
  console.log('Docking: horizontal crossing native page');
  await focusTestWindow();
  const cancelHold = async () => {
    await request('POST', `/session/${sessionId()}/actions`, { actions: [{ type: 'key', id: 'dock-key', actions: [{ type: 'keyDown', value: '\uE00C' }, { type: 'keyUp', value: '\uE00C' }] }] });
    await up();
  };
  await holdAtEdge(b.id,null);await checkPreview();
  assert.equal((await invoke('get_tabs')).split_layout,null,'card is visible over page center without docking');
  await cancelHold();
  const center = await box();
  await holdAtEdge(b.id, 'right', undefined, true);
  await until(() => Math.abs(fixture.reports.get('dock-a')?.width - center.width) <= 2, 'leaving the edge restores full native width');
  assert.ok(fixture.reports.get('dock-a').widths.some(width => Math.abs(width - (center.width - 8) / 2) <= 2), 'continuous edge crossing resized the native companion');
  await checkPreview();
  await cancelHold();
  await holdAtEdge(b.id,'left',a.id); await checkPreview();
  let firstWidth = await measurements.companion('dock-a', 'left');
  assert.equal((await invoke('get_tabs')).split_layout, null, 'preview does not split');
  assert.equal((await invoke('get_tabs')).tabs.find(t => t.is_active).id, a.id);
  await invoke('set_tab_pinned', { tabId: a.id, pinned: true });
  assert.equal((await invoke('get_tabs')).split_layout, null, 'unrelated session save keeps the committed layout');
  await measurements.companion('dock-a', 'left');
  await invoke('set_tab_pinned', { tabId: a.id, pinned: false });
  await resizeWindow(1160, 780);
  await wait(250);
  await checkPreview();
  firstWidth = await measurements.companion('dock-a', 'left');
  const firstTracking = await measurements.track('dock-a');
  await context.screenshot('dock-preview');
  await up();
  await until(async () => (await invoke('get_tabs')).split_layout?.left_tab_id === b.id, 'left drop');
  await measurements.continuous('dock-a', firstWidth, firstTracking);
  assert.equal((await invoke('get_tabs')).split_layout.right_tab_id, a.id);
  assert.equal((await invoke('get_tabs')).tabs.find(t => t.is_active).id, b.id);
  assert.deepEqual((await invoke('get_tabs')).tabs.map(t => t.id), order, 'docking does not reorder');
  const split = (await invoke('get_tabs')).split_layout;
  await invoke('commit_split_ratio', { key: `${split.workspace_id}:${split.left_tab_id}:${split.right_tab_id}`, ratio: 0.65 });
  assert.ok(split.right_tab_ids.includes(c.id), 'replacement starts as a background tab in its own pane');
  await dock(c.id, 'right', 'dock-b');
  const replacement = (await invoke('get_tabs')).split_layout;
  assert.equal(replacement.ratio, 0.65);
  assert.equal(replacement.left_tab_id, b.id);
  assert.deepEqual(replacement.right_tab_ids, split.right_tab_ids, 'replaced page remains in the same group');
  await dock(b.id, 'right', 'dock-c');
  assert.equal((await invoke('get_tabs')).split_layout.left_tab_id, c.id, 'paired tab swaps sides');
  assert.equal((await invoke('get_tabs')).split_layout.right_tab_id, b.id);
  assert.equal((await invoke('get_tabs')).tabs.find(t => t.id === b.id).navigation.can_go_back, true);

  const beforeCancel = (await invoke('get_tabs')).split_layout;
  await holdAtEdge(a.id,'left');
  await request('POST', `/session/${sessionId()}/actions`, { actions: [{ type: 'key', id: 'dock-key', actions: [{ type: 'keyDown', value: '\uE00C' }, { type: 'keyUp', value: '\uE00C' }] }] });
  await up(); assert.deepEqual((await invoke('get_tabs')).split_layout, beforeCancel);
  await measurements.companion('dock-c', 'right', 0.65);
  await until(() => script('return !document.querySelector(".is-dragging") && document.body.style.cursor!=="grabbing"'), 'drag cancelled');
  console.log('Docking: injected persistence failure');
  await invoke('get_history', { limit: 1 });
  await withScenarioDatabase(context.directory, async db => {
    const saved = db.prepare('SELECT * FROM workspace_splits').all();
    db.exec("CREATE TRIGGER fail_dock BEFORE INSERT ON workspace_splits BEGIN SELECT RAISE(ABORT,'injected docking failure'); END");
    try {
      await holdAtEdge(a.id,'left'); await checkPreview(); await up();
      await until(() => script('return document.querySelector("[role=alert]")?.textContent.length>0'), 'visible docking error');
      assert.deepEqual((await invoke('get_tabs')).split_layout, beforeCancel);
      assert.equal((await invoke('get_tabs')).tabs.find(t=>t.id===b.id).navigation.can_go_back,true);
      assert.deepEqual(db.prepare('SELECT * FROM workspace_splits').all(), saved);
      await measurements.companion('dock-c', 'right', 0.65);
    } finally { db.exec('DROP TRIGGER fail_dock'); }
  });
  await dock(a.id, 'left', 'dock-b');
  console.log('Docking: vertical tabs and resize');
  await context.openSettings(); await click('[data-testid=settings-appearance_layout]');
  await click('#setting-browser-layout .mini-pill:nth-child(2)'); await context.closeSettings();
  await until(() => script('return Boolean(document.querySelector(".tab-row"))'), 'vertical tabs');
  await wait(300); await resizeWindow(1000, 740); await wait(300);
  await holdAtEdge(b.id,null);await checkPreview();await cancelHold();
  await dock(c.id, 'right', 'dock-a');
  assert.equal((await invoke('get_tabs')).split_layout.left_tab_id, a.id);
  assert.equal((await invoke('get_tabs')).split_layout.ratio, 0.65);
  for (const name of ['dock-a', 'dock-b', 'dock-c']) {
    assert.equal(fixture.loads.get(name), 1, name + ' retains its document');
    assert.equal(fixture.reports.get(name).value, 'artificial-test-draft');
    // WebKitGTK has no CSS scroll anchoring: text that wraps above the anchor moves it, so Linux
    // checks that the page keeps its scroll position instead.
    if (process.platform === 'linux') assert.equal(fixture.reports.get(name).scroll, scrolls.get(name), name+' keeps its scroll position across reflow');
    else assert.ok(Math.abs(fixture.reports.get(name).scrollAnchor-anchors.get(name))<=1, name+' preserves its visible scroll anchor across reflow');
    assert.equal(fixture.reports.get(name).pageClicks,0,name+' receives no drag/drop click');
  }
  const saved = (await invoke('get_tabs')).split_layout;
  await restart(); assert.deepEqual((await invoke('get_tabs')).split_layout, saved);
  console.log('Docking: reorder and workspace transfer remain available');
  await focusTestWindow();
  await script(`window.reorderEvents=[];const root=document.querySelector('.browser-root');for(const type of ['pointerdown','pointermove','pointerup','lostpointercapture','blur'])window.addEventListener(type,e=>window.reorderEvents.push({type,x:e.clientX,y:e.clientY,buttons:e.buttons,capture:root.hasPointerCapture(e.pointerId||1),target:document.elementFromPoint(e.clientX||0,e.clientY||0)?.closest('[data-tab-id]')?.dataset.tabId,drag:document.querySelector('.is-dragging')?.dataset.tabId,order:[...document.querySelectorAll('.tab-row')].map(t=>t.dataset.tabId)}),true);`);
  const previousOrder=(await invoke('get_tabs')).tabs.map(tab=>tab.id);
  const dropOn = async (id,target) => {
    await focusTestWindow();
    const p=await point(id);
    await pointer([{type:'pointerMove',duration:0,...p},{type:'pointerDown',button:0},
      {type:'pointerMove',duration:60,x:p.x+8,y:p.y},{type:'pointerMove',duration:180,x:Math.round(target.x),y:Math.round(target.y)},{type:'pointerUp',button:0}]);
  };
  await dropOn(b.id,await point(a.id));
  try { await until(async()=> (await invoke('get_tabs')).tabs.map(tab=>tab.id).join()!==previousOrder.join(),'normal tab reorder'); }
  catch(error){console.log('Reorder diagnostics',JSON.stringify(await script('return {events:window.reorderEvents,focus:document.hasFocus(),error:document.querySelector("[role=alert]")?.textContent}')));throw error;}
  await until(async () => {
    const current = await invoke('get_tabs');
    const visibleOrder = await script('return [...document.querySelectorAll(".tab-row")].map(tab=>tab.dataset.tabId)');
    const split = current.split_layout;
    return visibleOrder.join() === [...split.left_tab_ids, ...split.right_tab_ids].join();
  }, 'reordered split rows rendered');
  await script('window.reorderEvents.length=0');
  const workspace=await script('const r=document.querySelector("[data-ws-id=ws-work]").getBoundingClientRect();return {x:r.left+r.width/2,y:r.top+r.height/2}');
  await dropOn(b.id,workspace);
  try { await until(async()=> (await invoke('get_tabs')).tabs.find(tab=>tab.id===b.id).workspace_id==='ws-work','workspace drag transfer'); }
  catch (error) { console.log('Transfer diagnostics', JSON.stringify(await script('return {events:window.reorderEvents,focus:document.hasFocus(),error:document.querySelector("[role=alert]")?.textContent}'))); throw error; }
  await invoke('switch_tab',{tabId:a.id});
  await invoke('set_split_view',{leftTabId:null,rightTabId:null});
  await until(()=>script('return document.querySelector(".tab-row.active")?.dataset.tabId===arguments[0]',a.id),'active drag source');
  await until(()=>script('return !document.querySelector(".split-divider") && document.querySelectorAll(".tab-row").length===2'),'transfer and split removal rendered');
  await wait(250);
  const other=(await invoke('get_tabs')).tabs.filter(tab=>tab.workspace_id==='ws-personal'&&tab.id!==a.id)
    .reduce((best,tab)=>!best||tab.last_active_epoch>best.last_active_epoch?tab:best,null);
  await dock(a.id,'right','dock-c',0.5);
  assert.equal((await invoke('get_tabs')).split_layout.left_tab_id,other.id,'active drag uses recent other tab');
  await checkUnloadedCompanion(context, { active: a, other, name: 'dock-c', holdAtEdge, checkPreview, cancelHold, up, measurements });
}
