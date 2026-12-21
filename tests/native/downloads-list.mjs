import assert from 'node:assert/strict';
import { truncateSync, unlinkSync } from 'node:fs';
import { resolve, relative, isAbsolute, toNamespacedPath } from 'node:path';
import { useAutomaticDownloads } from './download-preferences.mjs';
import { executableWithIcon, previewMedia } from './download-preview-fixtures.mjs';

export async function checkDownloadsList(c) {
  await useAutomaticDownloads(c);
  await c.invoke('set_download_security_level', { level: 'allow' });
  const { script, invoke, click, until, fixture } = c;
  const inside = action => c.withWebview('/index.html?surface=downloads', action);
  const shown = () => inside(() => until(() => script('return !!document.querySelector("[data-testid=downloads-dialog]")'), 'compact downloads surface'));
  const close = async () => { await click('[data-testid=close-downloads]'); await until(() => script('return !document.querySelector(".downloads-controller")'), 'downloads closed'); };
  const open = async () => { await click('[data-action=downloads]'); await shown(); };
  const expand = async () => { await click('[data-testid=download-add-toggle]'); await inside(() => until(() => script('return document.activeElement?.matches("[data-testid=download-url]")'), 'expanded link focus')); };
  const edit = value => inside(() => script('const e=document.querySelector("[data-testid=download-url]");e.value=arguments[0];e.dispatchEvent(new Event("input",{bubbles:true}));', value));
  const state = id => invoke('get_download_tasks').then(rows => rows.find(row => row.id === id));
  await invoke('create_tab', { url: fixture.origin + '/page/downloads-list' });
  await until(() => fixture.reports.has('downloads-list'), 'download page'); await c.focusWindow();
  const images = await script(`
    const c=document.createElement("canvas"); c.width=320; c.height=200;
    const ctx=c.getContext("2d"); ctx.fillStyle="#4477bb"; ctx.fillRect(0,0,320,200);
    ctx.fillStyle="#ffbb44"; ctx.fillRect(60,30,120,120);
    const icon=document.createElement("canvas"); icon.width=64; icon.height=64;
    const iconCtx=icon.getContext("2d");
    iconCtx.fillStyle="#208756"; iconCtx.fillRect(4,4,56,56);
    iconCtx.fillStyle="#ffbb44"; iconCtx.fillRect(15,18,34,29);
    const encode=(canvas,type)=>canvas.toDataURL(type).split(",")[1];
    return {png:encode(c,"image/png"),jpeg:encode(c,"image/jpeg"),icon:encode(icon,"image/png")};
  `);
  const bmp = Buffer.alloc(58); bmp.write('BM'); bmp.writeUInt32LE(58,2); bmp.writeUInt32LE(54,10); bmp.writeUInt32LE(40,14); bmp.writeInt32LE(1,18); bmp.writeInt32LE(1,22); bmp.writeUInt16LE(1,26); bmp.writeUInt16LE(24,28); bmp[54]=180; bmp[55]=100; bmp[56]=40;
  const name = 'a-very-long-picture-name-that-must-stay-on-one-line-'.repeat(3) + '.png';
  const icon = executableWithIcon(Buffer.from(images.icon,'base64'));
  const withoutIcon = Buffer.from(icon);
  withoutIcon.fill(0, 0x118, 0x120); // Clear the resource entry in the PE32+ data directory.
  const { pdf, mp4, hasPdf, hasVideo } = previewMedia(c.directory);
  let finishInstaller;
  const installerTransfer = new Promise(resolve => { finishInstaller = resolve; });
  const files = [
    [name, 'image/png', Buffer.from(images.png,'base64'), true],
    ['picture.jpg','image/jpeg',Buffer.from(images.jpeg,'base64'), true],
    ['picture.gif','image/gif',Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7','base64'), true],
    ['picture.bmp','image/bmp',bmp,true],
    ['setup.exe','application/octet-stream',icon,true],
    ['no-icon.exe','application/octet-stream',withoutIcon,false],
    ['corrupt.png','image/png',Buffer.from('not an image'),false],
    ['document.pdf','application/pdf',pdf,hasPdf],
    ['video.mp4','video/mp4',mp4,hasVideo],
  ];
  for (const [fileName,mime,bytes] of files) {
    const beforeFinish = fileName === 'setup.exe' ? installerTransfer : undefined;
    fixture.download.images.set(fileName,{mime,bytes,beforeFinish});
  }
  await open();
  assert.equal(await inside(() => script('return !!document.querySelector("[data-testid=download-url]")')),false);
  await expand(); await edit('https://fixture.example/draft');
  await click('[data-testid=download-add-toggle]'); await expand();
  assert.equal(await inside(() => script('return document.querySelector("[data-testid=download-url]").value')),'https://fixture.example/draft');
  await close(); await open();
  assert.equal(await inside(() => script('return !!document.querySelector("[data-testid=download-url]")')),false);
  await expand(); assert.equal(await inside(() => script('return document.querySelector("[data-testid=download-url]").value')),'https://fixture.example/draft');
  await edit('not a valid link'); await click('[data-testid=download-start]');
  await inside(() => until(() => script('return !!document.querySelector("[role=alert]") && !!document.querySelector("[data-testid=download-url]")'), 'invalid link keeps form visible'));
  await edit(fixture.origin + '/download/visual/' + name); await click('[data-testid=download-start]');
  const first = await until(async () => (await invoke('get_download_tasks')).find(row => row.url.includes('/download/visual/')), 'image download');
  await until(async () => (await state(first.id)).status === 'Completed', 'image completed');
  await inside(() => until(() => script('return !document.querySelector("[data-testid=download-url]") && document.activeElement?.matches("[data-testid=download-add-toggle]")'), 'successful link collapses form'));
  const tasks = [first];
  for(const [fileName] of files.slice(1)) {
    const task = await invoke('enqueue_download',{url:fixture.origin+'/download/visual/'+fileName});
    if (fileName === 'setup.exe') {
      try {
        await inside(() => until(() => script(`
          const row = [...document.querySelectorAll('[data-task-id]')].find(row => row.dataset.taskId === arguments[0]);
          return row?.dataset.status === 'Downloading' && !!row.querySelector('.download-file-preview svg');
        `, task.id), 'installer uses a type icon during download'));
        const pending = await invoke('get_download_visual',{source:{kind:'task',id:task.id}});
        assert.equal(pending.thumbnail_png,null);
      } finally {
        finishInstaller();
      }
    }
    await until(async () => (await state(task.id)).status === 'Completed','visual fixture completed'); tasks.push(task);
  }
  for(const [index, task] of tasks.entries()) {
    const visual = await invoke('get_download_visual',{source:{kind:'task',id:task.id}});
    assert.equal(visual.thumbnail_png?.startsWith('data:image/png;base64,') ?? false, files[index][3], files[index][0]);
    assert.ok(visual.size_bytes > 0);
  }
  await inside(() => until(() => script('return [...document.querySelectorAll(".download-file-preview img")].filter(e=>e.complete&&e.naturalWidth>0).length===arguments[0]',files.filter(file => file[3]).length), 'all available native previews'));
  const layout = await inside(() => script('const e=[...document.querySelectorAll("[data-task-id]")].find(e=>e.dataset.taskId===arguments[0]),n=e.querySelector(".download-name"),p=e.querySelector(".download-file-preview").getBoundingClientRect();return {height:e.getBoundingClientRect().height,nowrap:getComputedStyle(n).whiteSpace,ellipsis:getComputedStyle(n).textOverflow,truncated:n.scrollWidth>n.clientWidth,preview:[p.width,p.height],name:n.textContent,text:e.textContent}', first.id));
  assert.ok(layout.height <= 66); assert.equal(layout.nowrap,'nowrap'); assert.equal(layout.ellipsis,'ellipsis'); assert.equal(layout.truncated,true); assert.deepEqual(layout.preview,[40,40]);
  assert.ok(!layout.text.includes('http://') && !layout.text.includes('SHA-256'));
  await inside(() => c.screenshot('downloads-compact-list'));
  const firstPath = (await state(first.id)).save_path;
  const history = await invoke('get_downloads'); const old = history.find(row => row.save_path === firstPath);
  assert.ok((await invoke('get_download_visual',{source:{kind:'history',id:old.id}})).thumbnail_png);
  const installerPath = (await state(tasks[4].id)).save_path;
  const installerHistory = history.find(row => row.save_path === installerPath);
  // Icons are read from executables up to 32 MiB (visual/extra.rs); a larger one shows its type icon.
  truncateSync(installerPath, 30 * 1024 * 1024);
  const historicalInstaller = await invoke('get_download_visual',{source:{kind:'history',id:installerHistory.id}});
  assert.ok(historicalInstaller.thumbnail_png);
  assert.equal(historicalInstaller.size_bytes,30 * 1024 * 1024);
  truncateSync(installerPath, 34 * 1024 * 1024);
  const largeInstaller = await invoke('get_download_visual',{source:{kind:'history',id:installerHistory.id}});
  assert.equal(largeInstaller.thumbnail_png ?? null, null, 'no icon is read from an executable over 32 MiB');
  assert.equal(largeInstaller.size_bytes,34 * 1024 * 1024);
  for(const source of [{kind:'task',id:'../outside.png'},{kind:'history',id:-1},{kind:'task',id:first.id,path:'C:/Windows/file.png'},{kind:'history',id:99999999}]) await assert.rejects(invoke('get_download_visual',{source}));
  await inside(() => assert.rejects(invoke('get_download_visual',{source:{kind:'task',id:first.id}}),/restricted|denied|not allowed/i));
  const saved = (await state(first.id)).save_path, root = resolve(c.directory,'data','downloads');
  const child = relative(toNamespacedPath(root),toNamespacedPath(resolve(saved))); assert.ok(child && !child.startsWith('..') && !isAbsolute(child));
  unlinkSync(saved); assert.equal((await invoke('get_download_visual',{source:{kind:'task',id:first.id}})).thumbnail_png,null);
  await close(); await open();
  await inside(() => until(() => script('return ![...document.querySelectorAll("[data-task-id]")].find(e=>e.dataset.taskId===arguments[0])?.querySelector(".download-file-preview img")',first.id),'removed file falls back after reopening'));
  // The existing blank-input behavior still downloads the active page.
  await expand(); await edit(''); await click('[data-testid=download-start]');
  await until(async () => (await invoke('get_download_tasks')).some(row => row.url === fixture.origin + '/page/downloads-list'),'empty input uses active page');
  await close();
}
