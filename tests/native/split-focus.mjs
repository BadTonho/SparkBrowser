import assert from 'node:assert/strict';
import { createNativePointerSender } from './native-pointer.mjs';

// The selected split pane survives a restart, and a real click on the other pane selects it.
// Restoring a session creates both panes, and the engine focuses one of them by itself; that focus
// must not change the selection (it used to select the pane that was not selected).
export async function checkSplitFocus(context) {
  const { invoke, fixture, until, wait, restart, script } = context;
  const a = (await invoke('create_tab', { url: fixture.origin + '/page/focus-left' })).tabs.find(t => t.is_active);
  await until(() => fixture.reports.has('focus-left'), 'left page');
  const b = (await invoke('create_tab', { url: fixture.origin + '/page/focus-right' })).tabs.find(t => t.is_active);
  await until(() => fixture.reports.has('focus-right'), 'right page');
  await invoke('set_split_view', { leftTabId: a.id, rightTabId: b.id });
  const selection = async () => {
    const packet = await invoke('get_tabs');
    return { active: packet.tabs.find(t => t.is_active)?.id, focused: packet.split_layout?.focused_tab_id };
  };

  for (const id of [a.id, b.id, a.id]) {
    await invoke('switch_tab', { tabId: id });
    assert.deepEqual(await selection(), { active: id, focused: id });
    await restart();
    await until(() => fixture.reports.has('focus-left') && fixture.reports.has('focus-right'), 'both panes after restart');
    // Let the engine finish focusing the restored panes before checking.
    await wait(1000);
    assert.deepEqual(await selection(), { active: id, focused: id }, 'restart keeps the selected pane ' + id);
  }

  if (process.platform !== 'win32') return;
  // A click with the real mouse on the right pane selects it.
  const pointer = createNativePointerSender(context.directory);
  context.ownCleanup(() => pointer([{ type: 'pointerUp', button: 0 }]));
  await until(() => context.focusWindow().then(() => true, () => false), 'test window receives foreground focus');
  const frame = await script('const r=document.querySelector(".viewport-frame").getBoundingClientRect();return {left:r.left,top:r.top,width:r.width,height:r.height}');
  const y = Math.round(frame.top + frame.height / 2);
  const clickAt = share => pointer([{ type: 'pointerMove', duration: 0, x: Math.round(frame.left + frame.width * share), y }, { type: 'pointerDown', button: 0 }, { type: 'pause', duration: 80 }, { type: 'pointerUp', button: 0 }]);
  // The right pane may already hold the engine's focus from the restore: the click still selects it.
  await clickAt(0.75);
  await until(async () => (await selection()).focused === b.id, 'clicking the right pane selects it');
  assert.equal((await selection()).active, b.id);
  // The left pane gets focus from the click itself.
  await clickAt(0.25);
  await until(async () => (await selection()).focused === a.id, 'clicking the left pane selects it');
  assert.equal((await selection()).active, a.id);
}
