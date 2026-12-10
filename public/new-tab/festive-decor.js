// The festive decoration of the new tab (festive-season.js says which season it is): falling snow at
// Christmas, fireworks and confetti at New Year, bats and pumpkins at Halloween, petals and eggs at Easter.
// One light 2D canvas over the background and under the widgets, at most 30 frames a second. It does not
// run in Performance mode, with reduced motion, while the tab is hidden or when the decorations are off;
// if the canvas fails, only the decoration is lost.
(() => {
  const FRAME_MS = 1000 / 30;
  const TAU = Math.PI * 2;
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Festive decoration: ${context}: ${error?.message ?? error}`, { cause: error }));
  const random = (min, max) => min + Math.random() * (max - min);
  const pick = list => list[Math.floor(Math.random() * list.length)];

  let canvas = null, context = null, season = null, items = [], bursts = [], frame = 0, last = 0, width = 0, height = 0, ratio = 1;
  let nextBurst = 0;
  const reduced = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;

  function wanted() {
    const festive = window.__sparkFestive;
    if (!festive) return null;
    const now = festive.season();
    if (!now || !festive.prefs().decorations) return null;
    if ((window.__sparkPerformanceLevel?.() ?? 'off') !== 'off') return null;
    if (reduced?.matches || document.hidden) return null;
    return now;
  }

  // How many pieces fit the window: fewer on a small one, never a crowd.
  const countFor = per => Math.max(8, Math.min(per === 'few' ? 14 : 90, Math.round((width * height) / (per === 'few' ? 140000 : 22000))));

  function make(kind, spread) {
    const y = spread ? random(-height, height) : random(-60, -10);
    switch (kind) {
      case 'snow': return { kind, x: random(0, width), y, r: random(1.2, 3.6), speed: random(18, 55), sway: random(0.4, 1.4), phase: random(0, TAU), alpha: random(0.45, 0.95) };
      case 'confetti': return { kind, x: random(0, width), y, w: random(4, 8), h: random(8, 14), speed: random(30, 70), spin: random(-4, 4), angle: random(0, TAU), color: pick(['#f5d76e', '#ffffff', '#c9a227', '#e8e8f0', '#ffd1dc']) };
      case 'bat': {
        const left = Math.random() < 0.5;
        return { kind, x: spread ? random(0, width) : (left ? -40 : width + 40), y: random(height * 0.08, height * 0.6), dir: left ? 1 : -1, speed: random(40, 90), size: random(10, 20), phase: random(0, TAU) };
      }
      case 'pumpkin': return { kind, x: random(0, width), y: spread ? random(0, height + 60) : height + random(20, 60), r: random(9, 16), speed: random(6, 14), sway: random(0.3, 0.8), phase: random(0, TAU) };
      case 'petal': return { kind, x: random(0, width), y, w: random(5, 9), h: random(3, 5), speed: random(20, 45), spin: random(-2, 2), angle: random(0, TAU), sway: random(0.5, 1.2), phase: random(0, TAU), color: pick(['#f8bbd0', '#e1bee7', '#fff9c4', '#c5e1a5']) };
      case 'egg': return { kind, x: random(0, width), y, r: random(7, 11), speed: random(16, 28), spin: random(-0.6, 0.6), angle: random(-0.4, 0.4), color: pick(['#b39ddb', '#f8bbd0', '#a5d6a7', '#fff59d', '#81d4fa']), stripe: pick(['#ffffff', '#7e57c2', '#ec407a']) };
      default: return null;
    }
  }
  function populate() {
    items = [];
    bursts = [];
    const add = (kind, per) => { for (let i = 0; i < countFor(per); i++) items.push(make(kind, true)); };
    if (season === 'christmas') add('snow');
    else if (season === 'newyear') add('confetti', 'few');
    else if (season === 'halloween') { add('bat', 'few'); add('pumpkin', 'few'); }
    else if (season === 'easter') { add('petal'); add('egg', 'few'); }
  }

  function burst() {
    const color = pick(['#f5d76e', '#ffffff', '#ff6b6b', '#7dd3fc', '#c4b5fd']);
    const x = random(width * 0.15, width * 0.85), y = random(height * 0.1, height * 0.45);
    const sparks = [];
    for (let i = 0; i < 46; i++) {
      const angle = (i / 46) * TAU + random(-0.05, 0.05), speed = random(60, 150);
      sparks.push({ x, y, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed });
    }
    bursts.push({ color, sparks, age: 0, life: 1.6 });
  }

  function step(dt, time) {
    for (const item of items) {
      switch (item.kind) {
        case 'snow':
          item.y += item.speed * dt;
          item.x += Math.sin(time * item.sway + item.phase) * 12 * dt;
          break;
        case 'confetti': case 'petal':
          item.y += item.speed * dt;
          item.angle += item.spin * dt;
          if (item.kind === 'petal') item.x += Math.sin(time * item.sway + item.phase) * 20 * dt;
          break;
        case 'egg':
          item.y += item.speed * dt;
          item.angle += item.spin * dt * 0.3;
          break;
        case 'bat':
          item.x += item.dir * item.speed * dt;
          item.y += Math.sin(time * 2 + item.phase) * 14 * dt;
          break;
        case 'pumpkin':
          item.y -= item.speed * dt;
          item.x += Math.sin(time * item.sway + item.phase) * 8 * dt;
          break;
      }
    }
    // Pieces that left the window come back from where they enter.
    items = items.map(item => {
      const gone = item.kind === 'bat' ? (item.dir > 0 ? item.x > width + 60 : item.x < -60)
        : item.kind === 'pumpkin' ? item.y < -40 : item.y > height + 40;
      return gone ? make(item.kind, false) : item;
    });
    if (season === 'newyear') {
      nextBurst -= dt;
      if (nextBurst <= 0) { burst(); nextBurst = random(1.2, 3); }
      for (const item of bursts) {
        item.age += dt;
        for (const spark of item.sparks) {
          spark.x += spark.vx * dt; spark.y += spark.vy * dt;
          spark.vx *= 0.985; spark.vy = spark.vy * 0.985 + 60 * dt;
        }
      }
      bursts = bursts.filter(item => item.age < item.life);
    }
  }

  function drawBat(item, time) {
    const flap = Math.sin(time * 12 + item.phase) * 0.6;
    const s = item.size;
    context.save();
    context.translate(item.x, item.y);
    context.scale(item.dir, 1);
    context.fillStyle = 'rgba(20, 8, 30, 0.85)';
    context.beginPath();
    context.moveTo(0, 0);
    context.quadraticCurveTo(-s * 0.6, -s * (0.5 + flap), -s * 1.3, -s * 0.1 * (1 + flap));
    context.quadraticCurveTo(-s * 0.8, s * 0.05, -s * 0.5, s * 0.25);
    context.quadraticCurveTo(-s * 0.25, s * 0.05, 0, s * 0.3);
    context.quadraticCurveTo(s * 0.25, s * 0.05, s * 0.5, s * 0.25);
    context.quadraticCurveTo(s * 0.8, s * 0.05, s * 1.3, -s * 0.1 * (1 + flap));
    context.quadraticCurveTo(s * 0.6, -s * (0.5 + flap), 0, 0);
    context.fill();
    context.restore();
  }
  function drawPumpkin(item) {
    const r = item.r;
    context.save();
    context.translate(item.x, item.y);
    context.globalAlpha = 0.85;
    context.fillStyle = '#ff7a1a';
    for (const dx of [-0.45, 0, 0.45]) {
      context.beginPath();
      context.ellipse(dx * r, 0, r * 0.62, r * 0.8, 0, 0, TAU);
      context.fill();
    }
    context.fillStyle = '#3d6b2a';
    context.fillRect(-r * 0.1, -r * 1.05, r * 0.2, r * 0.35);
    context.fillStyle = 'rgba(40, 14, 0, 0.75)';
    context.beginPath();
    context.moveTo(-r * 0.45, -r * 0.15); context.lineTo(-r * 0.25, -r * 0.4); context.lineTo(-r * 0.1, -r * 0.15);
    context.moveTo(r * 0.45, -r * 0.15); context.lineTo(r * 0.25, -r * 0.4); context.lineTo(r * 0.1, -r * 0.15);
    context.fill();
    context.restore();
  }
  function draw(time) {
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, width, height);
    for (const item of items) {
      switch (item.kind) {
        case 'snow':
          context.globalAlpha = item.alpha;
          context.fillStyle = '#ffffff';
          context.beginPath();
          context.arc(item.x, item.y, item.r, 0, TAU);
          context.fill();
          break;
        case 'confetti': case 'petal':
          context.save();
          context.translate(item.x, item.y);
          context.rotate(item.angle);
          context.globalAlpha = item.kind === 'petal' ? 0.85 : 0.9;
          context.fillStyle = item.color;
          if (item.kind === 'petal') { context.beginPath(); context.ellipse(0, 0, item.w, item.h, 0, 0, TAU); context.fill(); }
          else context.fillRect(-item.w / 2, -item.h / 2 * Math.abs(Math.cos(item.angle * 2)), item.w, item.h * Math.abs(Math.cos(item.angle * 2)) + 1);
          context.restore();
          break;
        case 'egg':
          context.save();
          context.translate(item.x, item.y);
          context.rotate(item.angle);
          context.globalAlpha = 0.9;
          context.fillStyle = item.color;
          context.beginPath();
          context.ellipse(0, 0, item.r * 0.75, item.r, 0, 0, TAU);
          context.fill();
          context.fillStyle = item.stripe;
          context.globalAlpha = 0.7;
          context.fillRect(-item.r * 0.75, -item.r * 0.12, item.r * 1.5, item.r * 0.24);
          context.restore();
          break;
        case 'bat': context.globalAlpha = 1; drawBat(item, time); break;
        case 'pumpkin': drawPumpkin(item); break;
      }
    }
    for (const item of bursts) {
      const fade = Math.max(0, 1 - item.age / item.life);
      context.globalAlpha = fade;
      context.fillStyle = item.color;
      for (const spark of item.sparks) { context.beginPath(); context.arc(spark.x, spark.y, 1.8, 0, TAU); context.fill(); }
    }
    context.globalAlpha = 1;
  }

  function resize() {
    if (!canvas) return;
    ratio = Math.min(window.devicePixelRatio || 1, 1.5);
    width = Math.max(1, window.innerWidth || 1);
    height = Math.max(1, window.innerHeight || 1);
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
  }

  function loop(now) {
    frame = 0;
    if (!season) return;
    frame = requestAnimationFrame(loop);
    if (now - last < FRAME_MS) return;
    const dt = Math.min(0.1, (now - (last || now)) / 1000);
    last = now;
    try {
      step(dt, now / 1000);
      draw(now / 1000);
    } catch (error) {
      log(`drawing the ${season} decoration`, error);
      stop();
    }
  }
  function stop() {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    season = null;
    items = [];
    bursts = [];
    if (canvas) {
      canvas.hidden = true;
      context?.clearRect(0, 0, canvas.width, canvas.height);
      canvas.width = 0;
      canvas.height = 0;
    }
  }
  function refresh() {
    const now = wanted();
    if (now === season && (frame || !now)) return;
    stop();
    if (!now) return;
    try {
      canvas = canvas ?? document.getElementById('festive-decor');
      context = context ?? canvas?.getContext('2d') ?? null;
      if (!canvas || !context) throw new Error('the decoration canvas is not available');
    } catch (error) { log('starting', error); return; }
    season = now;
    canvas.hidden = false;
    resize();
    populate();
    last = 0;
    nextBurst = 0.8;
    frame = requestAnimationFrame(loop);
  }

  window.__sparkFestiveDecor = { refresh, running: () => Boolean(season) };
  window.addEventListener('spark-festive-season', refresh);
  window.addEventListener('spark-performance-mode', refresh);
  window.addEventListener('resize', () => { if (season) { resize(); populate(); } });
  document.addEventListener('visibilitychange', refresh);
  reduced?.addEventListener?.('change', refresh);
  // Performance mode lives in shared storage: another tab may turn it on.
  window.addEventListener('storage', () => refresh());
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', refresh);
  else refresh();
})();
