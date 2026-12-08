(() => {
  const $ = id => (typeof document !== 'undefined' && typeof document.getElementById === 'function' ? document.getElementById(id) : null);
  const DB_NAME = 'spark_newtab_wallpaper';
  const DB_VERSION = 1;
  const STORE_NAME = 'wallpaper';
  const KEY = 'current';
  const OPFS_FILE = 'spark-wallpaper-media';

  let labels = {};
  let currentMedia = null; // { mediaType: 'image' | 'video', url: string, blob?: Blob }
  let activeBlobUrl = null;
  let databasePromise = null;
  let recordPromise = null;
  let recordVersion = 0;
  let renderedRecord = undefined;
  const text = key => labels[`newtab.widgets.${key}`] ?? key;

  const getStorage = key => {
    try {
      return (typeof localStorage !== 'undefined' && localStorage.getItem(key)) || null;
    } catch (error) {
      logFailure(`Wallpaper preferences: read ${key}`, error);
      return null;
    }
  };

  const setStorage = (key, value) => {
    try {
      if (typeof localStorage !== 'undefined') localStorage.setItem(key, value);
    } catch (error) { logFailure(`Wallpaper preferences: write ${key}`, error); }
  };

  const logFailure = (context, error) => {
    window.__sparkLogIgnored?.(new Error(`${context}: ${error?.message ?? error}`, { cause: error }));
  };
  const framing = window.__sparkCreateWallpaperFraming(getStorage, setStorage, logFailure);

  function readDimming() {
    const dim = Number.parseInt(getStorage('spark_wallpaper_dim') ?? '40', 10);
    return Math.min(90, Math.max(0, Number.isFinite(dim) ? dim : 40));
  }

  function renderDimming(dim) {
    for (const id of ['wallpaper-overlay', 'wallpaper-preview-overlay', 'schedule-wallpaper-overlay']) {
      $(id)?.style.setProperty('--wallpaper-dim', String(dim / 100));
    }
    const dimVal = $('wallpaper-dim-val');
    if (dimVal) dimVal.textContent = `${dim}%`;
  }

  function cleanupUrls() {
    if (activeBlobUrl && typeof URL !== 'undefined' && typeof URL.revokeObjectURL === 'function') {
      try { URL.revokeObjectURL(activeBlobUrl); } catch (error) { window.__sparkLogIgnored?.(error); }
      activeBlobUrl = null;
    }
  }

  function openDB() {
    if (databasePromise) return databasePromise;
    databasePromise = new Promise((resolve, reject) => {
      if (typeof indexedDB === 'undefined') {
        reject(new Error('IndexedDB unavailable'));
        return;
      }
      try {
        const req = indexedDB.open(DB_NAME, DB_VERSION);
        req.onupgradeneeded = () => {
          const db = req.result;
          if (!db.objectStoreNames.contains(STORE_NAME)) {
            db.createObjectStore(STORE_NAME);
          }
        };
        req.onsuccess = () => {
          const db = req.result;
          db.onversionchange = () => { db.close?.(); databasePromise = null; };
          resolve(db);
        };
        req.onerror = () => reject(req.error);
      } catch (e) {
        reject(e);
      }
    }).catch(error => { databasePromise = null; throw error; });
    return databasePromise;
  }

  function invalidateRecord() { recordVersion++; recordPromise = null; }

  async function getStoredWallpaper() {
    if (recordPromise) return recordPromise;
    const pending = readStoredWallpaper().catch(error => {
      logFailure('Wallpaper storage: read saved wallpaper', error);
      if (recordPromise === pending) recordPromise = null;
      return undefined;
    });
    recordPromise = pending;
    return pending;
  }

  async function readStoredWallpaper(key = KEY) {
    const db = await openDB();
    return new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, 'readonly');
      const req = tx.objectStore(STORE_NAME).get(key);
      req.onsuccess = () => resolve(req.result || null);
      req.onerror = () => reject(req.error);
    });
  }

  async function getOpfsRoot() {
    if (typeof navigator === 'undefined' || typeof navigator.storage?.getDirectory !== 'function') return null;
    try {
      return await navigator.storage.getDirectory();
    } catch (error) {
      logFailure('Wallpaper storage: open OPFS', error);
      return null;
    }
  }

  async function writeOpfsFile(blob, fileName = OPFS_FILE) {
    const root = await getOpfsRoot();
    if (!root) return false;
    let writable = null;
    try {
      const handle = await root.getFileHandle(fileName, { create: true });
      if (typeof handle?.createWritable !== 'function') return false;
      writable = await handle.createWritable();
      await writable.write(blob);
      await writable.close();
      return true;
    } catch (error) {
      if (writable && typeof writable.abort === 'function') {
        try { await writable.abort(); } catch (abortError) { logFailure('Wallpaper storage: abort OPFS write', abortError); }
      }
      logFailure('Wallpaper storage: write OPFS file', error);
      return false;
    }
  }

  async function readOpfsFile(fileName, mime) {
    const root = await getOpfsRoot();
    if (!root) return null;
    try {
      const handle = await root.getFileHandle(fileName || OPFS_FILE);
      const file = await handle.getFile();
      if (!file || !file.size) return null;
      if (!file.type && mime && typeof File === 'function') {
        return new File([file], file.name || OPFS_FILE, { type: mime, lastModified: file.lastModified });
      }
      return file;
    } catch (error) {
      if (error?.name !== 'NotFoundError') logFailure('Wallpaper storage: read OPFS file', error);
      return null;
    }
  }

  async function deleteOpfsFile(fileName) {
    const root = await getOpfsRoot();
    if (!root) return;
    try {
      await root.removeEntry(fileName || OPFS_FILE);
    } catch (error) {
      if (error?.name !== 'NotFoundError') logFailure('Wallpaper storage: delete OPFS file', error);
    }
  }

  function putStoredRecord(record, key = KEY) {
    return openDB().then(db => new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, 'readwrite');
      const req = tx.objectStore(STORE_NAME).put(record, key);
      let settled = false;
      const done = () => { if (!settled) { settled = true; resolve(); } };
      const fail = err => { if (!settled) { settled = true; reject(err); } };
      if ('oncomplete' in tx) tx.oncomplete = done;
      else req.onsuccess = done;
      tx.onabort = () => fail(tx.error ?? new Error('IndexedDB transaction aborted'));
      tx.onerror = () => fail(tx.error ?? req.error);
      req.onerror = () => fail(req.error);
    }));
  }

  // Videos go to a file of their own when the engine allows it; `key` and `fileName` name one saved background.
  async function writeRecord(media, key, fileName) {
    let record = media;
    if ((media?.mediaType === 'video' || media?.mediaType === 'audio') && media.blob) {
      if (await writeOpfsFile(media.blob, fileName)) {
        record = {
          mediaType: media.mediaType,
          mime: media.mime || media.blob.type || (media.mediaType === 'audio' ? 'audio/mpeg' : 'video/mp4'),
          storage: 'opfs',
          fileName,
          ...(media.name ? { name: media.name } : {})
        };
      } else {
        await deleteOpfsFile(fileName);
      }
    } else {
      await deleteOpfsFile(fileName);
    }
    await putStoredRecord(record, key);
  }

  async function saveStoredWallpaper(media) {
    try {
      await writeRecord(media, KEY, OPFS_FILE);
      invalidateRecord();
    } catch (e) {
      console.error('Failed to save wallpaper', e);
      throw e;
    }
  }

  async function deleteRecord(key, fileName) {
    await deleteOpfsFile(fileName);
    const db = await openDB();
    await new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, 'readwrite');
      const req = tx.objectStore(STORE_NAME).delete(key);
      let settled = false;
      const done = () => { if (!settled) { settled = true; resolve(); } };
      const fail = err => { if (!settled) { settled = true; reject(err); } };
      if ('oncomplete' in tx) tx.oncomplete = done;
      else req.onsuccess = done;
      tx.onabort = () => fail(tx.error ?? new Error('IndexedDB transaction aborted'));
      tx.onerror = () => fail(tx.error ?? req.error);
      req.onerror = () => fail(req.error);
    });
  }

  async function deleteStoredWallpaper() {
    try {
      await deleteRecord(KEY, OPFS_FILE);
      invalidateRecord();
    } catch (error) { window.__sparkLogIgnored?.(error); }
  }

  // Large pictures are scaled down to keep the page light; when that is not possible the file is kept as it is.
  async function shrinkImage(img, file) {
    let w = img.naturalWidth || img.width;
    let h = img.naturalHeight || img.height;
    const maxDim = 2560;
    if (typeof document === 'undefined' || (w <= maxDim && h <= maxDim)) return file;
    try {
      if (w > h) {
        h = Math.round((h * maxDim) / w);
        w = maxDim;
      } else {
        w = Math.round((w * maxDim) / h);
        h = maxDim;
      }
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d');
      if (!ctx) return file;
      ctx.drawImage(img, 0, 0, w, h);
      if (typeof canvas.toBlob !== 'function') return file;
      return await new Promise(res => canvas.toBlob(res, 'image/jpeg', 0.9)) || file;
    } catch (error) {
      logFailure('Wallpaper: scale down an image', error);
      return file;
    }
  }

  const MAX_MEDIA_SIZE = 1024 * 1024 * 1024; // 1 GB
  const isVideoFile = file => file.type.startsWith('video/') || /\.(mp4|webm|ogg)$/i.test(file.name);

  const decodeImage = file => new Promise((resolve, reject) => {
    const source = URL.createObjectURL(file);
    const img = new Image();
    const finish = (settle, value) => { URL.revokeObjectURL(source); settle(value); };
    img.onload = async () => finish(resolve, await shrinkImage(img, file));
    img.onerror = () => finish(reject, new Error('Could not decode the image'));
    img.src = source;
  });

  function blobOfDataUrl(url) {
    const match = /^data:([^;,]*)(;base64)?,(.*)$/s.exec(url);
    if (!match) return null;
    try {
      const raw = match[2] ? atob(match[3]) : decodeURIComponent(match[3]);
      const bytes = new Uint8Array(raw.length);
      for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
      return new Blob([bytes], { type: match[1] || 'image/jpeg' });
    } catch (error) {
      logFailure('Wallpaper storage: read an old saved picture', error);
      return null;
    }
  }

  // Other backgrounds kept beside the current one (the ones of the time of day) are named by `slot`. The current
  // one keeps the file name it always had, which the Remove button and older pages use.
  const slotFile = slot => slot === KEY ? OPFS_FILE : `${OPFS_FILE}-${slot.replace(/[^a-z0-9]+/gi, '-')}`;
  window.__sparkWallpaperMedia = {
    // `audio` keeps the file as it is (the background music); otherwise it is an image or a video.
    async save(slot, file, { audio = false } = {}) {
      const mediaType = audio ? 'audio' : isVideoFile(file) ? 'video' : 'image';
      if (file.size > MAX_MEDIA_SIZE) {
        const code = mediaType === 'audio' ? 'musicFileTooLarge' : mediaType === 'video' ? 'wallpaperVideoTooLarge' : 'wallpaperImageTooLarge';
        throw Object.assign(new Error('The file is over 1 GB'), { code });
      }
      const blob = mediaType === 'image' ? await decodeImage(file) : file;
      await writeRecord({ mediaType, mime: blob.type || file.type || (mediaType === 'audio' ? 'audio/mpeg' : mediaType === 'video' ? 'video/mp4' : 'image/jpeg'), blob, name: audio ? String(file.name || '').slice(0, 200) : undefined }, slot, slotFile(slot));
      return { mediaType };
    },
    async load(slot) {
      const record = await readStoredWallpaper(slot);
      if (!record) return null;
      // Old pages kept the picture as a data: address (alone or as `dataUrl`).
      const dataUrl = typeof record === 'string' ? record : record.dataUrl;
      if (!record.blob && record.storage !== 'opfs' && typeof dataUrl === 'string') {
        const blob = blobOfDataUrl(dataUrl);
        return blob ? { mediaType: blob.type.startsWith('video/') ? 'video' : 'image', blob, name: '' } : null;
      }
      const blob = record.storage === 'opfs' ? await readOpfsFile(record.fileName, record.mime) : record.blob;
      return blob ? { mediaType: record.mediaType || (blob.type?.startsWith('video/') ? 'video' : 'image'), blob, name: record.name ?? '' } : null;
    },
    // Keeps a file as it was loaded (a copy between slots, a file from a preset), without scaling pictures again.
    async store(slot, { mediaType, mime, blob, name }) {
      if (!['image', 'video', 'audio'].includes(mediaType) || !blob) throw new Error(`Wallpaper media: nothing to keep in ${slot}`);
      if (blob.size > MAX_MEDIA_SIZE) throw Object.assign(new Error('The file is over 1 GB'), { code: mediaType === 'audio' ? 'musicFileTooLarge' : mediaType === 'video' ? 'wallpaperVideoTooLarge' : 'wallpaperImageTooLarge' });
      await writeRecord({ mediaType, mime: mime || blob.type || (mediaType === 'audio' ? 'audio/mpeg' : mediaType === 'video' ? 'video/mp4' : 'image/jpeg'), blob, ...(name ? { name: String(name).slice(0, 200) } : {}) }, slot, slotFile(slot));
      if (slot === KEY) invalidateRecord();
    },
    async remove(slot) {
      await deleteRecord(slot, slotFile(slot));
      if (slot === KEY) invalidateRecord();
    },
  };

  function notifyUpdated() {
    setStorage('spark_wallpaper_updated', Date.now().toString());
  }

  function setStatus(msg) {
    const status = $('wallpaper-status');
    if (status) status.textContent = msg;
  }

  function isPreviewVisible() {
    const panel = $('settings-panel');
    if (!panel || typeof panel.open !== 'boolean') return true;
    if (!panel.open) return false;
    return !$('wallpaper-section')?.hidden && !$('wallpaper-media-panel')?.hidden;
  }

  // A Wallpaper Engine web wallpaper runs in a frame of its own origin: it cannot reach this page,
  // open windows or navigate it, and the pointer passes through it to the page controls.
  let webFrame = null;
  function showWebFrame(container, url) {
    if (webFrame?.getAttribute('src') === url) return;
    stopWebFrame();
    sceneSize = null;
    sceneSnapshot = null;
    webFrame = document.createElement('iframe');
    webFrame.id = 'wallpaper-web';
    webFrame.title = '';
    webFrame.tabIndex = -1;
    webFrame.setAttribute('aria-hidden', 'true');
    webFrame.setAttribute('sandbox', 'allow-scripts allow-same-origin');
    webFrame.setAttribute('allow', 'autoplay');
    webFrame.setAttribute('referrerpolicy', 'no-referrer');
    webFrame.src = url;
    container.append(webFrame);
  }
  function stopWebFrame() {
    if (!webFrame) return;
    webFrame.remove();
    webFrame = null;
  }
  // The size of the flat scene the frame plays, once its player says it: the frame and the preview
  // picture are then framed like a picture of that size. Until then, and for web wallpapers and 3D
  // scenes, both fill their box.
  let sceneSize = null;
  // A picture of the scene as the background shows it, which its player sends: the panel's preview
  // shows it instead of the scene's own preview picture.
  let sceneSnapshot = null;
  function syncSceneFraming() {
    const preview = $('wallpaper-preview');
    if (preview && currentMedia?.mediaType === 'web') {
      const shown = sceneSnapshot ?? currentMedia.preview;
      preview.hidden = !shown;
      if (shown && preview.getAttribute('src') !== shown) preview.src = shown;
    }
    for (const node of [webFrame, preview]) {
      if (!node?.dataset) continue;
      const web = node === webFrame || currentMedia?.mediaType === 'web';
      if (web && sceneSize) {
        node.dataset.sceneWidth = String(sceneSize.width);
        node.dataset.sceneHeight = String(sceneSize.height);
        delete node.dataset.fill;
      } else {
        delete node.dataset.sceneWidth;
        delete node.dataset.sceneHeight;
        if (web) node.dataset.fill = '';
        else delete node.dataset.fill;
      }
    }
    framing.render();
  }
  // The Audio equalizer's levels, and pausing, reach the wallpaper the way Wallpaper Engine sends them.
  const postToWeb = message => { try { webFrame?.contentWindow?.postMessage(message, '*'); } catch (error) { logFailure('Wallpaper: message the web wallpaper', error); } };
  window.addEventListener('spark-audio-frame', event => {
    const bands = event.detail?.bands;
    if (webFrame && Array.isArray(bands) && bands.length === 32) postToWeb({ type: 'spark-we-audio', bands: event.detail.status === 'ready' ? bands : Array(32).fill(0) });
  });
  window.addEventListener('spark-performance-mode', () => postToWeb({ type: 'spark-we-paused', paused: Boolean(window.__sparkPerformanceMode?.()) }));
  // A Wallpaper Engine scene (Spark's scene player) follows the pointer for its parallax and effects;
  // the pointer itself stays on the page. Once a frame is enough.
  const isScene = () => /\/__spark_scene\//.test(webFrame?.getAttribute('src') ?? '');
  let pointerFrame = 0, pointerAt = null;
  window.addEventListener('pointermove', event => {
    if (!isScene()) return;
    // Where the pointer is on the scene, which a zoom or a position may move off the page's edges.
    const box = webFrame.getBoundingClientRect();
    pointerAt = { x: (event.clientX - box.left) / Math.max(1, box.width), y: (event.clientY - box.top) / Math.max(1, box.height) };
    if (pointerFrame) return;
    pointerFrame = requestAnimationFrame(() => {
      pointerFrame = 0;
      if (pointerAt) postToWeb({ type: 'spark-we-pointer', ...pointerAt });
    });
  }, { passive: true });
  // The scene player says what it could not draw: the scene shows its preview picture instead, or
  // plays without some of its parts (particles, text...). Both go to the error log.
  window.addEventListener('message', event => {
    const data = event.data;
    if (!webFrame || event.source !== webFrame.contentWindow || data?.type !== 'spark-scene') return;
    if (data.status === 'snapshot') {
      if (typeof data.url === 'string' && data.url.startsWith('data:image/')) {
        sceneSnapshot = data.url;
        syncSceneFraming();
      }
      return;
    }
    if (data.status === 'size') {
      const width = Number(data.width), height = Number(data.height);
      sceneSize = width > 0 && height > 0 && Number.isFinite(width) && Number.isFinite(height) ? { width, height } : null;
      syncSceneFraming();
      return;
    }
    const problems = Array.isArray(data.problems) ? data.problems.map(String).slice(0, 20).join('; ') : '';
    if (data.status === 'fallback') logFailure('Wallpaper Engine scene: showing its preview picture instead', `${String(data.reason ?? 'unknown reason')}${problems ? ` (${problems})` : ''}`);
    else if (data.status === 'partial') logFailure('Wallpaper Engine scene: some of its parts are not drawn', problems || 'unknown parts');
  });

  function stopVideoElement(node) {
    if (!node) return;
    try { node.pause?.(); } catch (error) { window.__sparkLogIgnored?.(error); }
    if (node.getAttribute('src')) {
      node.removeAttribute('src');
      try { node.load?.(); } catch (error) { window.__sparkLogIgnored?.(error); }
    }
  }

  function syncVideoPreview() {
    // A fresh picture of a scene each time the panel shows its preview.
    if (currentMedia?.mediaType === 'web' && isScene() && isPreviewVisible()) postToWeb({ type: 'spark-we-snapshot' });
    const videoPreview = $('wallpaper-video-preview');
    if (!videoPreview) return;
    if (currentMedia?.mediaType === 'video' && currentMedia.url && isPreviewVisible()) {
      videoPreview.hidden = false;
      if (videoPreview.getAttribute('src') !== currentMedia.url) {
        videoPreview.src = currentMedia.url;
        try {
          videoPreview.play()?.catch(error => logFailure('Wallpaper preview: play video', error));
        } catch (error) {
          logFailure('Wallpaper preview: start video playback', error);
        }
      }
      framing.render();
      return;
    }
    videoPreview.hidden = true;
    stopVideoElement(videoPreview);
  }

  let loadInFlight = null;

  async function loadMediaRecord() {
    if (loadInFlight) {
      await loadInFlight;
    }
    const run = performLoadMediaRecord();
    loadInFlight = run;
    try {
      await run;
    } finally {
      if (loadInFlight === run) loadInFlight = null;
    }
  }

  async function performLoadMediaRecord() {
    // The desktop wallpaper or a Wallpaper Engine one (system-wallpaper.js) takes the place of the file.
    const external = window.__sparkWallpaperExternal?.() ?? null;
    if (external) {
      if (external === renderedRecord) return;
      framing.discardGesture();
      cleanupUrls();
      currentMedia = external.media ? { mediaType: external.media.mediaType, url: external.media.url, preview: external.media.preview ?? null } : null;
      renderedRecord = external;
      return;
    }
    const version = recordVersion;
    const record = await getStoredWallpaper();
    if (version !== recordVersion) return performLoadMediaRecord();
    // IndexedDB failed to read: keep renderedRecord unset so the next trigger can retry.
    if (record === undefined) return;
    if (record === renderedRecord) return;

    if (!record) {
      framing.discardGesture();
      cleanupUrls();
      currentMedia = null;
      renderedRecord = record;
      return;
    }

    if (typeof record === 'string') {
      framing.discardGesture();
      cleanupUrls();
      const isVideo = record.startsWith('data:video/');
      currentMedia = {
        mediaType: isVideo ? 'video' : 'image',
        url: record
      };
      renderedRecord = record;
      return;
    }

    if (record.storage === 'opfs') {
      const file = await readOpfsFile(record.fileName, record.mime);
      if (version !== recordVersion) return performLoadMediaRecord();
      if (!file) {
        // Leave renderedRecord unset so a transient OPFS lock/read failure retries instead of sticking blank.
        cleanupUrls();
        currentMedia = null;
        renderedRecord = undefined;
        return;
      }
      framing.discardGesture();
      cleanupUrls();
      const url = typeof URL !== 'undefined' && typeof URL.createObjectURL === 'function'
        ? URL.createObjectURL(file)
        : '';
      activeBlobUrl = url;
      currentMedia = {
        mediaType: record.mediaType || (record.mime?.startsWith('video/') ? 'video' : 'image'),
        url,
        blob: file
      };
      renderedRecord = record;
      return;
    }

    if (record.blob) {
      const mediaType = record.mediaType || (record.mime?.startsWith('video/') ? 'video' : 'image');
      let mediaBlob = record.blob;
      // Migrate existing IndexedDB video blobs to OPFS so Chromium/WebView2 streams from an OS-backed File.
      if (mediaType === 'video' && await writeOpfsFile(record.blob)) {
        const migrated = await readOpfsFile(OPFS_FILE, record.mime || record.blob.type || 'video/mp4');
        if (version !== recordVersion) return performLoadMediaRecord();
        if (migrated) {
          mediaBlob = migrated;
          const nextRecord = {
            mediaType: 'video',
            mime: record.mime || record.blob.type || 'video/mp4',
            storage: 'opfs',
            fileName: OPFS_FILE
          };
          putStoredRecord(nextRecord).catch(error => logFailure('Wallpaper storage: migrate video to OPFS', error));
        }
      }
      framing.discardGesture();
      cleanupUrls();
      const url = typeof URL !== 'undefined' && typeof URL.createObjectURL === 'function'
        ? URL.createObjectURL(mediaBlob)
        : (record.dataUrl || '');
      activeBlobUrl = url;
      currentMedia = {
        mediaType,
        url,
        blob: mediaBlob
      };
      renderedRecord = record;
      return;
    }

    framing.discardGesture();
    cleanupUrls();
    if (record.dataUrl) {
      currentMedia = {
        mediaType: record.mediaType || 'image',
        url: record.dataUrl
      };
    } else {
      currentMedia = null;
    }
    renderedRecord = record;
  }

  async function applyWallpaper() {
    await loadMediaRecord();

    const isEnabled = getStorage('spark_wallpaper_enabled') === 'true';
    const dim = readDimming();
    const container = $('wallpaper-container');
    const image = $('wallpaper-image');
    const video = $('wallpaper-video');
    const enabledToggle = $('wallpaper-enabled');
    const options = $('wallpaper-options');
    const dimInput = $('wallpaper-dim');
    const preview = $('wallpaper-preview');
    const videoPreview = $('wallpaper-video-preview');
    const editor = $('wallpaper-editor');
    const removeBtn = $('wallpaper-remove');

    if (enabledToggle) enabledToggle.checked = isEnabled;
    if (options) options.hidden = !isEnabled;
    if (dimInput) dimInput.value = dim.toString();
    renderDimming(dim);

    // The background of the time of day, when there is one, takes the place of everything chosen here.
    const scheduled = window.__sparkBackgroundSchedule?.override() ?? null;
    // A custom background (Nebula, chosen in Personalizado) is drawn instead of the picture or video.
    const customOn = scheduled ? scheduled.kind === 'look' : getStorage('spark_custom_background') !== null;
    // The ultra performance level shows no background at all, only the page color.
    const bare = window.__sparkPerformanceLevel?.() === 'ultra';
    const active = isEnabled && Boolean(currentMedia?.url) && !customOn && !scheduled && !bare;

    if (container) {
      if (active) {
        container.hidden = false;
        if (document.body) document.body.classList.add('has-wallpaper');

        if (currentMedia.mediaType !== 'web') stopWebFrame();
        if (currentMedia.mediaType === 'web') {
          if (image) {
            image.hidden = true;
            image.removeAttribute('src');
          }
          if (video) {
            video.hidden = true;
            stopVideoElement(video);
          }
          showWebFrame(container, currentMedia.url);
        } else if (currentMedia.mediaType === 'video') {
          if (image) {
            image.hidden = true;
            image.removeAttribute('src');
          }
          if (video) {
            video.hidden = false;
            if (video.getAttribute('src') !== currentMedia.url) {
              video.src = currentMedia.url;
              try {
                video.play()?.catch(error => logFailure('Wallpaper: play video', error));
              } catch (error) {
                logFailure('Wallpaper: start video playback', error);
              }
            }
          }
        } else {
          if (video) {
            video.hidden = true;
            stopVideoElement(video);
          }
          if (image) {
            image.hidden = false;
            if (image.getAttribute('src') !== currentMedia.url) image.src = currentMedia.url;
          }
        }
      } else {
        container.hidden = true;
        stopWebFrame();
        if (document.body) document.body.classList.toggle('has-wallpaper', !bare && (customOn || Boolean(scheduled)));
        if (image) {
          image.hidden = true;
          image.removeAttribute('src');
        }
        if (video) {
          video.hidden = true;
          stopVideoElement(video);
        }
      }
    }

    if (editor && removeBtn) {
      if (currentMedia?.url) {
        editor.hidden = false;
        // Only a file chosen here can be removed here.
        removeBtn.hidden = Boolean(window.__sparkWallpaperExternal?.());
        if (currentMedia.mediaType === 'web') {
          // The page itself runs only as the background: the panel shows its preview picture.
          if (videoPreview) {
            videoPreview.hidden = true;
            stopVideoElement(videoPreview);
          }
          if (preview) {
            // A picture of a scene as it is drawn, once its player sends one.
            const shown = sceneSnapshot ?? currentMedia.preview;
            preview.hidden = !shown;
            if (!shown) preview.removeAttribute('src');
            else if (preview.getAttribute('src') !== shown) preview.src = shown;
          }
        } else if (currentMedia.mediaType === 'video') {
          if (preview) {
            preview.hidden = true;
            preview.removeAttribute('src');
          }
          syncVideoPreview();
        } else {
          if (videoPreview) {
            videoPreview.hidden = true;
            stopVideoElement(videoPreview);
          }
          if (preview) {
            preview.hidden = false;
            if (preview.getAttribute('src') !== currentMedia.url) preview.src = currentMedia.url;
          }
        }
      } else {
        editor.hidden = true;
        removeBtn.hidden = true;
        if (preview) {
          preview.hidden = true;
          preview.removeAttribute('src');
        }
        if (videoPreview) {
          videoPreview.hidden = true;
          stopVideoElement(videoPreview);
        }
      }
    }
    syncSceneFraming();
  }

  function initFramingHelp() {
    const help = $('wallpaper-help');
    const tooltip = $('wallpaper-help-tooltip');
    const reopen = () => help.removeAttribute('data-dismissed');
    help.addEventListener('pointerenter', reopen);
    help.addEventListener('focusin', reopen);
    $('wallpaper-help-button').addEventListener('click', reopen);
    $('settings-panel').addEventListener('keydown', event => {
      if (event.key !== 'Escape' || getComputedStyle(tooltip).display === 'none') return;
      event.preventDefault();
      help.setAttribute('data-dismissed', '');
    });
  }

  function initControls() {
    framing.init();
    initFramingHelp();
    const backgroundVideo = $('wallpaper-video');
    backgroundVideo?.addEventListener('error', () => {
      if (!backgroundVideo.getAttribute('src')) return;
      logFailure('Wallpaper: play video', backgroundVideo.error ?? new Error('Could not decode media'));
    });
    backgroundVideo?.addEventListener('ended', () => {
      if (!backgroundVideo.getAttribute('src') || !backgroundVideo.loop) return;
      backgroundVideo.currentTime = 0;
      try {
        backgroundVideo.play()?.catch(error => logFailure('Wallpaper: replay video', error));
      } catch (error) {
        logFailure('Wallpaper: restart video playback', error);
      }
    });
    if (typeof MutationObserver === 'function') {
      const previewObserver = new MutationObserver(syncVideoPreview);
      const settingsPanel = $('settings-panel');
      if (settingsPanel) previewObserver.observe(settingsPanel, { attributes: true, attributeFilter: ['open'] });
      for (const id of ['wallpaper-section', 'wallpaper-media-panel']) {
        const node = $(id);
        if (node) previewObserver.observe(node, { attributes: true, attributeFilter: ['hidden'] });
      }
    }
    for (const type of ['image', 'video']) {
      const preview = $(type === 'image' ? 'wallpaper-preview' : 'wallpaper-video-preview');
      preview?.addEventListener('error', () => {
        if (!preview.getAttribute('src')) return;
        logFailure(`Wallpaper preview: load ${type}`, preview.error ?? new Error('Could not decode media'));
        setStatus(text('wallpaperError'));
      });
    }
    const enabledToggle = $('wallpaper-enabled');
    const dimInput = $('wallpaper-dim');
    const fileInput = $('wallpaper-file');
    const chooseBtn = $('wallpaper-choose');
    const removeBtn = $('wallpaper-remove');

    if (enabledToggle) {
      enabledToggle.addEventListener('change', async event => {
        $('menu-item-wallpaper')?.click();
        const checked = event.target.checked;
        setStorage('spark_wallpaper_enabled', checked ? 'true' : 'false');
        await applyWallpaper();
        if (checked && !currentMedia?.url) {
          setStatus(text('chooseWallpaper'));
        } else {
          setStatus('');
        }
      });
    }

    if (dimInput) {
      dimInput.addEventListener('input', event => renderDimming(Number(event.target.value)));
      dimInput.addEventListener('change', event => {
        setStorage('spark_wallpaper_dim', event.target.value);
      });
    }

    if (chooseBtn && fileInput) {
      chooseBtn.addEventListener('click', () => {
        fileInput.value = '';
        fileInput.click();
      });

      fileInput.addEventListener('change', () => {
        const file = fileInput.files?.[0];
        if (!file) return;

        const isVideo = isVideoFile(file);

        if (isVideo) {
          if (file.size > MAX_MEDIA_SIZE) {
            setStatus(text('wallpaperVideoTooLarge'));
            return;
          }

          setStatus(text('wallpaperLoading'));
          saveStoredWallpaper({
            mediaType: 'video',
            mime: file.type || 'video/mp4',
            blob: file
          })
          .then(async () => {
            framing.reset();
            setStorage('spark_wallpaper_enabled', 'true');
            notifyUpdated();
            await applyWallpaper();
            setStatus(text('wallpaperSaved'));
          })
          .catch(() => setStatus(text('wallpaperError')));
          return;
        }

        if (file.size > MAX_MEDIA_SIZE) {
          setStatus(text('wallpaperImageTooLarge'));
          return;
        }

        setStatus(text('wallpaperLoading'));
        const loadImage = (source, release) => {
          if (typeof Image === 'undefined') {
            saveStoredWallpaper({
              mediaType: 'image',
              mime: file.type || 'image/png',
              blob: file
            })
              .then(async () => {
                framing.reset();
                setStorage('spark_wallpaper_enabled', 'true');
                notifyUpdated();
                await applyWallpaper();
                setStatus(text('wallpaperSaved'));
              })
              .catch(() => setStatus(text('wallpaperError')))
              .finally(release);
            return;
          }

          const img = new Image();
          img.onload = async () => {
            const finalBlob = await shrinkImage(img, file);

            try {
              await saveStoredWallpaper({
                mediaType: 'image',
                mime: finalBlob.type || file.type || 'image/jpeg',
                blob: finalBlob
              });
              framing.reset();
              setStorage('spark_wallpaper_enabled', 'true');
              notifyUpdated();
              await applyWallpaper();
              setStatus(text('wallpaperSaved'));
            } catch {
              setStatus(text('wallpaperError'));
            } finally {
              release();
            }
          };
          img.onerror = () => { release(); setStatus(text('wallpaperError')); };
          img.src = source;
        };
        if (typeof URL !== 'undefined' && typeof URL.createObjectURL === 'function') {
          const source = URL.createObjectURL(file);
          loadImage(source, () => URL.revokeObjectURL(source));
        } else {
          const reader = new FileReader();
          reader.onload = () => loadImage(reader.result, () => {});
          reader.onerror = () => setStatus(text('wallpaperError'));
          reader.readAsDataURL(file);
        }
      });
    }

    if (removeBtn) {
      removeBtn.addEventListener('click', async () => {
        cleanupUrls();
        await deleteStoredWallpaper();
        notifyUpdated();
        await applyWallpaper();
        setStatus('');
      });
    }
  }

  // Cross-tab synchronization via storage events
  if (typeof window !== 'undefined' && typeof window.addEventListener === 'function') {
    window.addEventListener('storage', event => {
      if (framing.handlesStorage(event.key)) {
        framing.render();
        return;
      }
      if (
        event.key === 'spark_wallpaper_updated' ||
        event.key === 'spark_wallpaper_enabled' ||
        event.key === 'spark_wallpaper_dim' ||
        event.key === 'spark_custom_background'
      ) {
        if (event.key === 'spark_wallpaper_updated') invalidateRecord();
        applyWallpaper();
      }
    });

    // The custom background was chosen or removed in this same page.
    window.addEventListener('spark-custom-background', () => { applyWallpaper(); });
    window.addEventListener('spark-background-schedule', () => { applyWallpaper(); });
    window.addEventListener('spark-wallpaper-source', () => { applyWallpaper(); });
    // Entering or leaving the ultra performance level shows or hides the background.
    window.addEventListener('spark-performance-mode', () => { applyWallpaper(); });

    window.addEventListener('spark-new-tab', event => {
      labels = event.detail.labels || {};
      for (const node of document.querySelectorAll?.('[data-label]') ?? []) {
        const val = text(node.dataset.label);
        if (node.classList?.contains('icon-button')) {
          node.title = val;
          node.setAttribute('aria-label', val);
        } else {
          node.textContent = val;
        }
      }
      applyWallpaper();
    });

    window.addEventListener('pageshow', event => {
      if (event.persisted) applyWallpaper();
    });

    if (typeof document !== 'undefined') {
      document.addEventListener?.('visibilitychange', () => {
        if (document.visibilityState === 'visible' && getStorage('spark_wallpaper_enabled') === 'true' && !currentMedia?.url) {
          applyWallpaper();
        }
      });
      if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', () => {
          initControls();
          applyWallpaper();
        });
      } else {
        initControls();
        applyWallpaper();
      }
    }
  }
})();
