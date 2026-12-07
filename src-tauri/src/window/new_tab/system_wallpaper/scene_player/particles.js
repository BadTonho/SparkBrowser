// Spark's Wallpaper Engine scene player: particle systems (sparks, embers, rain, dust, snow...).
//
// A particle file (particles/*.json) lists emitters (where and how fast particles appear),
// initializers (each particle's lifetime, size, color, speed...), operators (what happens to it while
// it lives: gravity, fading, turbulence...) and a renderer (sprites, or sprites stretched along their
// path). This simulates them on the processor, in the object's own units (y up), and hands the player
// one row of numbers per living particle to draw. Rows are INSTANCE numbers long:
// x, y, z, size, rotation, r, g, b, alpha, u0, v0, u1, v1, trail x, trail y, unused.
(() => {
  const scene = (globalThis.SparkScene ??= {});
  const INSTANCE = 16;
  // A corner of a particle as Wallpaper Engine's own particle shaders read it: a_Position (3),
  // a_TexCoordVec4 (corner u and v, z turn, size), a_TexCoordC2 (x and y turns), a_Color (4) and
  // a_TexCoordVec4C1 (speed, and how far through its life the particle is).
  const CORNER = 17;
  const CORNER_LAYOUT = [
    { name: 'a_Position', size: 3, offset: 0 },
    { name: 'a_TexCoordVec4', size: 4, offset: 3 },
    { name: 'a_TexCoordC2', size: 2, offset: 7 },
    { name: 'a_Color', size: 4, offset: 9 },
    { name: 'a_TexCoordVec4C1', size: 4, offset: 13 },
  ];
  const CORNER_UV = [[0, 0], [1, 0], [0, 1], [1, 1]];
  const TAU = Math.PI * 2;
  // No more than this many particles in one system, whatever its file asks for.
  const MAX_PER_SYSTEM = 6000;

  function vec(value, fallback) {
    if (value && typeof value === 'object' && !Array.isArray(value) && 'value' in value) value = value.value;
    if (typeof value === 'number' && Number.isFinite(value)) return [value, value, value];
    const list = typeof value === 'string' ? value.trim().split(/[\s,]+/).map(Number) : Array.isArray(value) ? value.map(Number) : [];
    if (!list.length || !list.every(Number.isFinite)) return [...fallback];
    while (list.length < 3) list.push(list.length === 1 ? list[0] : 0);
    return list.slice(0, 3);
  }
  function num(value, fallback) {
    if (value && typeof value === 'object' && !Array.isArray(value) && 'value' in value) value = value.value;
    const n = typeof value === 'string' ? Number(value.trim().split(/\s+/)[0]) : Number(value);
    return value != null && Number.isFinite(n) ? n : fallback;
  }
  // A rotation or angular speed: a single number is about the z axis (the one 2D scenes turn around).
  function zVec(value, fallback) {
    if (typeof value === 'number' || (typeof value === 'string' && !/\s/.test(value.trim()))) {
      const n = num(value, NaN);
      if (Number.isFinite(n)) return [0, 0, n];
    }
    return vec(value, fallback);
  }

  // A small seeded random source, so a scene looks the same each time it opens (and tests can repeat).
  function randomSource(seed = 1) {
    let s = seed >>> 0 || 1;
    return () => {
      s ^= s << 13; s >>>= 0;
      s ^= s >>> 17;
      s ^= s << 5; s >>>= 0;
      return s / 4294967296;
    };
  }

  // Smooth 3D noise from -1 to 1 (gradient noise), for turbulence.
  const PERM = new Uint8Array(512);
  {
    const next = randomSource(1234567);
    const order = Array.from({ length: 256 }, (_, i) => i);
    for (let i = 255; i > 0; i--) { const j = Math.floor(next() * (i + 1)); [order[i], order[j]] = [order[j], order[i]]; }
    for (let i = 0; i < 512; i++) PERM[i] = order[i & 255];
  }
  const fade = t => t * t * t * (t * (t * 6 - 15) + 10);
  function grad(hash, x, y, z) {
    const h = hash & 15, u = h < 8 ? x : y, v = h < 4 ? y : h === 12 || h === 14 ? x : z;
    return ((h & 1) ? -u : u) + ((h & 2) ? -v : v);
  }
  function noise(x, y, z) {
    const X = Math.floor(x) & 255, Y = Math.floor(y) & 255, Z = Math.floor(z) & 255;
    x -= Math.floor(x); y -= Math.floor(y); z -= Math.floor(z);
    const u = fade(x), v = fade(y), w = fade(z);
    const A = PERM[X] + Y, AA = PERM[A] + Z, AB = PERM[A + 1] + Z, B = PERM[X + 1] + Y, BA = PERM[B] + Z, BB = PERM[B + 1] + Z;
    const lerp = (a, b, t) => a + (b - a) * t;
    return lerp(
      lerp(lerp(grad(PERM[AA], x, y, z), grad(PERM[BA], x - 1, y, z), u), lerp(grad(PERM[AB], x, y - 1, z), grad(PERM[BB], x - 1, y - 1, z), u), v),
      lerp(lerp(grad(PERM[AA + 1], x, y, z - 1), grad(PERM[BA + 1], x - 1, y, z - 1), u), lerp(grad(PERM[AB + 1], x, y - 1, z - 1), grad(PERM[BB + 1], x - 1, y - 1, z - 1), u), v),
      w);
  }
  // Three unrelated noise values: a direction that changes smoothly through space and time.
  function noise3(x, y, z) {
    return [noise(x, y, z), noise(x + 31.416, y - 47.853, z + 12.793), noise(x - 19.12, y + 73.31, z - 61.77)];
  }

  // A value between min and max; `exponent` above 1 leans towards min.
  function between(random, min, max, exponent = 1) {
    const r = exponent === 1 ? random() : Math.pow(random(), Math.max(0.0001, exponent));
    return min + (max - min) * r;
  }
  const lerp = (a, b, t) => a + (b - a) * t;
  // `life` (0 to 1) mapped from [start, end] onto [from, to], held at the ends.
  function ramp(life, start, end, from, to) {
    if (life <= start) return from;
    if (life >= end || end <= start) return to;
    return lerp(from, to, (life - start) / (end - start));
  }

  // What a scene object changes in its particle file ("instanceoverride"): multipliers, and a color.
  function overrides(object, properties, userValue = v => v) {
    const given = object?.instanceoverride ?? {};
    const read = key => userValue(given[key], properties);
    const factor = key => { const n = num(read(key), 1); return n >= 0 ? n : 1; };
    const color = given.colorn != null ? vec(read('colorn'), [1, 1, 1]) : given.color != null ? vec(read('color'), [255, 255, 255]).map(c => c / 255) : [1, 1, 1];
    return { alpha: factor('alpha'), count: factor('count'), rate: factor('rate'), lifetime: factor('lifetime'), size: factor('size'), speed: factor('speed'), color };
  }

  // The parts of a particle file this player knows, with Wallpaper Engine's defaults filled in.
  // `unknown` lists what it does not know, so the player can say so.
  function parse(definition, override = overrides(null)) {
    const unknown = [];
    const emitters = [];
    for (const item of definition?.emitter ?? []) {
      const name = String(item?.name ?? '');
      if (name !== 'sphererandom' && name !== 'boxrandom') { unknown.push(`particle emitter ${name}`); continue; }
      const box = name === 'boxrandom';
      emitters.push({
        box,
        origin: vec(item.origin, [0, 0, 0]),
        directions: vec(item.directions, [1, 1, 0]),
        sign: vec(item.sign, [0, 0, 0]),
        distanceMin: box ? vec(item.distancemin, [0, 0, 0]) : num(item.distancemin, 0),
        distanceMax: box ? vec(item.distancemax, [128, 128, 0]) : num(item.distancemax, 256),
        speedMin: num(item.speedmin, 0),
        speedMax: num(item.speedmax, num(item.speedmin, 0)),
        rate: num(item.rate, 5) * override.rate,
        instantaneous: Math.max(0, Math.round(num(item.instantaneous, 0) * override.rate)),
        continuous: !(num(item.instantaneous, 0) > 0) || item.rate != null,
        duration: num(item.duration, 0),
        delay: num(item.delay, 0),
      });
    }
    const initializers = [];
    for (const item of definition?.initializer ?? []) {
      const name = String(item?.name ?? '');
      const exponent = num(item.exponent, 1);
      switch (name) {
        case 'lifetimerandom': initializers.push({ name, min: num(item.min, 1), max: num(item.max, num(item.min, 1)), exponent }); break;
        case 'sizerandom': initializers.push({ name, min: num(item.min, 20), max: num(item.max, num(item.min, 20)), exponent }); break;
        case 'alpharandom': initializers.push({ name, min: num(item.min, 1), max: num(item.max, num(item.min, 1)), exponent }); break;
        case 'colorrandom': initializers.push({ name, min: vec(item.min, [255, 255, 255]), max: vec(item.max, vec(item.min, [255, 255, 255])), exponent }); break;
        case 'velocityrandom': initializers.push({ name, min: vec(item.min, [-32, -32, 0]), max: vec(item.max, [32, 32, 0]), exponent }); break;
        case 'rotationrandom': initializers.push({ name, min: zVec(item.min, [0, 0, 0]), max: zVec(item.max, [0, 0, TAU]), exponent }); break;
        case 'angularvelocityrandom': initializers.push({ name, min: zVec(item.min, [0, 0, -5]), max: zVec(item.max, [0, 0, 5]), exponent }); break;
        case 'turbulentvelocityrandom':
          initializers.push({ name, speedMin: num(item.speedmin, 100), speedMax: num(item.speedmax, 250), scale: num(item.scale, 1),
            offset: num(item.offset, 0), phaseMax: num(item.phasemax, 0.1), timeScale: num(item.timescale, 1) });
          break;
        default: unknown.push(`particle initializer ${name}`);
      }
    }
    const operators = [];
    for (const item of definition?.operator ?? []) {
      const name = String(item?.name ?? '');
      switch (name) {
        case 'movement': operators.push({ name, gravity: vec(item.gravity, [0, 0, 0]), drag: num(item.drag, 0) }); break;
        case 'angularmovement': operators.push({ name, force: zVec(item.force, [0, 0, 0]), drag: num(item.drag, 0) }); break;
        case 'alphafade': operators.push({ name, fadeIn: num(item.fadeintime, 0.5), fadeOut: num(item.fadeouttime, 0.5) }); break;
        case 'sizechange': operators.push({ name, start: num(item.starttime, 0), end: num(item.endtime, 1), from: num(item.startvalue, 1), to: num(item.endvalue, 0) }); break;
        case 'colorchange': operators.push({ name, start: num(item.starttime, 0), end: num(item.endtime, 1), from: vec(item.startvalue, [1, 1, 1]), to: vec(item.endvalue, [1, 1, 1]) }); break;
        case 'alphachange': operators.push({ name, start: num(item.starttime, 0), end: num(item.endtime, 1), from: num(item.startvalue, 1), to: num(item.endvalue, 0) }); break;
        case 'oscillatealpha':
        case 'oscillatesize':
          operators.push({ name, frequencyMin: num(item.frequencymin, 0), frequencyMax: num(item.frequencymax, 10), scaleMin: num(item.scalemin, 0), scaleMax: num(item.scalemax, 1),
            phaseMin: num(item.phasemin, 0), phaseMax: num(item.phasemax, TAU) });
          break;
        case 'oscillateposition':
          operators.push({ name, frequencyMin: num(item.frequencymin, 0), frequencyMax: num(item.frequencymax, 10), scaleMin: num(item.scalemin, 0), scaleMax: num(item.scalemax, 1),
            phaseMin: num(item.phasemin, 0), phaseMax: num(item.phasemax, TAU), mask: vec(item.mask, [1, 1, 0]) });
          break;
        case 'turbulence':
          operators.push({ name, speedMin: num(item.speedmin, 500), speedMax: num(item.speedmax, 1000), scale: num(item.scale, 0.005), timeScale: num(item.timescale, 1),
            phaseMin: num(item.phasemin, 0), phaseMax: num(item.phasemax, 0.1), mask: vec(item.mask, [1, 1, 0]) });
          break;
        case 'vortex':
          operators.push({ name, axis: vec(item.axis, [0, 0, 1]), controlPoint: num(item.controlpoint, 0), distanceInner: num(item.distanceinner, 500), distanceOuter: num(item.distanceouter, 650),
            speedInner: num(item.speedinner, 2500), speedOuter: num(item.speedouter, 0), offset: vec(item.offset, [0, 0, 0]) });
          break;
        case 'controlpointattract':
          operators.push({ name, controlPoint: num(item.controlpoint, 0), origin: vec(item.origin, [0, 0, 0]), scale: num(item.scale, 1), threshold: num(item.threshold, 512) });
          break;
        default: unknown.push(`particle operator ${name}`);
      }
    }
    const rendererItem = (definition?.renderer ?? [])[0] ?? { name: 'sprite' };
    const rendererName = String(rendererItem.name ?? 'sprite');
    if (!['sprite', 'spritetrail', 'rope', 'ropetrail'].includes(rendererName)) unknown.push(`particle renderer ${rendererName}`);
    if (rendererName === 'rope' || rendererName === 'ropetrail') unknown.push(`particle renderer ${rendererName} (drawn as ${rendererName === 'rope' ? 'sprites' : 'trails'})`);
    const trail = rendererName === 'spritetrail' || rendererName === 'ropetrail';
    const controlPoints = [];
    for (const item of definition?.controlpoint ?? []) {
      const id = num(item?.id, controlPoints.length);
      controlPoints[id] = { offset: vec(item.offset, [0, 0, 0]), pointer: Boolean((num(item.flags, 0) & 1) || item.locktopointer) };
    }
    return {
      maxCount: Math.max(0, Math.min(MAX_PER_SYSTEM, Math.round(num(definition?.maxcount, 100) * override.count))),
      startTime: Math.max(0, num(definition?.starttime, 0)),
      animation: String(definition?.animationmode ?? 'sequence'),
      sequence: num(definition?.sequencemultiplier, 1) || 1,
      emitters, initializers, operators, controlPoints,
      renderer: { trail, length: num(rendererItem.length, 0.05), maxLength: num(rendererItem.maxlength, 10), minLength: num(rendererItem.minlength, 0) },
      override, unknown,
    };
  }

  // A running particle system. `options.frames` are the texture's sprite frames as [u0, v0, u1, v1]
  // (one frame for a plain picture); `options.seed` makes it repeatable.
  function create(definition, options = {}) {
    const info = definition?.emitters ? definition : parse(definition, options.override);
    const random = randomSource(options.seed ?? 1);
    const frames = options.frames?.length ? options.frames : [[0, 0, 1, 1]];
    const particles = [];
    const emitterState = info.emitters.map(() => ({ carry: 0, burst: false }));
    let time = 0;

    function spawn(emitter, at) {
      if (particles.length >= info.maxCount) return null;
      const p = { x: 0, y: 0, z: 0, vx: 0, vy: 0, vz: 0, rx: 0, ry: 0, rz: 0, ax: 0, ay: 0, az: 0,
        age: 0, life: 1, size: 20, baseSize: 20, r: 1, g: 1, b: 1, baseColor: [1, 1, 1], alpha: 1, baseAlpha: 1,
        frame: 0, seed: random(), per: [] };
      let offset;
      if (emitter.box) {
        offset = [0, 1, 2].map(i => {
          const span = Math.max(0, emitter.distanceMax[i] - emitter.distanceMin[i]);
          const value = emitter.distanceMin[i] + random() * span;
          return random() < 0.5 ? -value : value;
        });
      } else {
        let d = [0, 1, 2].map(i => (random() * 2 - 1) * emitter.directions[i]);
        let length = Math.hypot(...d);
        if (length < 1e-6) { d = [emitter.directions[0] ? 1 : 0, emitter.directions[0] ? 0 : 1, 0]; length = 1; }
        d = d.map((v, i) => {
          v /= length;
          if (emitter.sign[i] > 0) v = Math.abs(v); else if (emitter.sign[i] < 0) v = -Math.abs(v);
          return v;
        });
        const distance = lerp(emitter.distanceMin, emitter.distanceMax, random());
        offset = d.map(v => v * distance);
        const speed = lerp(emitter.speedMin, emitter.speedMax, random()) * info.override.speed;
        p.vx = d[0] * speed; p.vy = d[1] * speed; p.vz = d[2] * speed;
      }
      p.x = emitter.origin[0] + offset[0] + (at?.[0] ?? 0);
      p.y = emitter.origin[1] + offset[1] + (at?.[1] ?? 0);
      p.z = emitter.origin[2] + offset[2] + (at?.[2] ?? 0);
      for (const init of info.initializers) {
        switch (init.name) {
          case 'lifetimerandom': p.life = Math.max(0.01, between(random, init.min, init.max, init.exponent)); break;
          case 'sizerandom': p.baseSize = between(random, init.min, init.max, init.exponent); break;
          case 'alpharandom': p.baseAlpha = between(random, init.min, init.max, init.exponent); break;
          case 'colorrandom': {
            const t = init.exponent === 1 ? random() : Math.pow(random(), init.exponent);
            p.baseColor = [0, 1, 2].map(i => lerp(init.min[i], init.max[i], t) / 255);
            break;
          }
          case 'velocityrandom': {
            const s = info.override.speed;
            p.vx += lerp(init.min[0], init.max[0], random()) * s;
            p.vy += lerp(init.min[1], init.max[1], random()) * s;
            p.vz += lerp(init.min[2], init.max[2], random()) * s;
            break;
          }
          case 'rotationrandom': p.rx = lerp(init.min[0], init.max[0], random()); p.ry = lerp(init.min[1], init.max[1], random()); p.rz = lerp(init.min[2], init.max[2], random()); break;
          case 'angularvelocityrandom': p.ax = lerp(init.min[0], init.max[0], random()); p.ay = lerp(init.min[1], init.max[1], random()); p.az = lerp(init.min[2], init.max[2], random()); break;
          case 'turbulentvelocityrandom': {
            // Upwards, turned aside by the noise field where the particle starts: `scale` says how far
            // it may turn (fire and embers rise in a loose column), `offset` leans it to one side.
            const phase = random() * Math.max(init.phaseMax, 0.0001) * 100;
            const n = noise(p.x * 0.01 + phase, p.y * 0.01, time * init.timeScale);
            const angle = Math.PI / 2 + (n * 2 + init.offset * 0.25) * Math.PI * Math.min(1, init.scale);
            const speed = lerp(init.speedMin, init.speedMax, random()) * info.override.speed;
            p.vx += Math.cos(angle) * speed;
            p.vy += Math.sin(angle) * speed;
            break;
          }
        }
      }
      p.life *= info.override.lifetime;
      p.baseSize *= info.override.size;
      p.baseAlpha *= info.override.alpha;
      p.baseColor = p.baseColor.map((c, i) => c * info.override.color[i]);
      p.frame = info.animation === 'randomframe' ? Math.floor(random() * frames.length) : 0;
      for (const op of info.operators) {
        if (op.name === 'oscillatealpha' || op.name === 'oscillatesize') {
          p.per.push({ f: lerp(op.frequencyMin, op.frequencyMax, random()), s: lerp(op.scaleMin, op.scaleMax, random()), ph: lerp(op.phaseMin, op.phaseMax, random()) });
        } else if (op.name === 'oscillateposition') {
          p.per.push({ f: [0, 1, 2].map(() => lerp(op.frequencyMin, op.frequencyMax, random())), s: [0, 1, 2].map(() => lerp(op.scaleMin, op.scaleMax, random())),
            ph: [0, 1, 2].map(() => lerp(op.phaseMin, op.phaseMax, random())), last: [0, 0, 0] });
        } else if (op.name === 'turbulence') {
          p.per.push({ speed: lerp(op.speedMin, op.speedMax, random()), ph: lerp(op.phaseMin, op.phaseMax, random()) });
        } else p.per.push(null);
      }
      p.size = p.baseSize; p.alpha = p.baseAlpha; [p.r, p.g, p.b] = p.baseColor;
      particles.push(p);
      return p;
    }

    // Where a control point is, in the system's units: its offset, or the pointer when it follows it.
    function controlPoint(index, context) {
      const point = info.controlPoints[index];
      if (point?.pointer && context?.pointer) return context.pointer;
      return point?.offset ?? [0, 0, 0];
    }

    function emit(dt, context) {
      const born = [];
      info.emitters.forEach((emitter, i) => {
        const s = emitterState[i];
        if (time < emitter.delay) return;
        if (!s.burst) {
          s.burst = true;
          for (let n = 0; n < emitter.instantaneous; n++) { const p = spawnFrom(emitter, context); if (p) born.push(p); }
        }
        if (!emitter.continuous || (emitter.duration > 0 && time - emitter.delay > emitter.duration)) return;
        s.carry += emitter.rate * dt;
        const count = Math.floor(s.carry);
        s.carry -= count;
        for (let n = 0; n < count; n++) { const p = spawnFrom(emitter, context); if (p) born.push(p); else { s.carry = 0; break; } }
      });
      return born;
    }
    // A new particle where the context says (a child system follows its parent's particles), or
    // none when the context has no place to give.
    function spawnFrom(emitter, context) {
      const at = context?.spawnAt ? context.spawnAt() : undefined;
      return at === null ? null : spawn(emitter, at);
    }
    // Particles at `at` at once, as each emitter's burst (or one each): a child system started by its
    // parent's particles being born or dying.
    function burst(at) {
      const born = [];
      for (const emitter of info.emitters) {
        for (let n = 0; n < Math.max(1, emitter.instantaneous); n++) { const p = spawn(emitter, at); if (p) born.push(p); }
      }
      return born;
    }

    // Moves the system on by `dt` seconds. `context.pointer` is the pointer in the system's units;
    // `context.spawnAt()` may give a place new particles start from (for child systems).
    // Returns the particles that were born and those that died in this step.
    function update(dt, context = {}) {
      time += dt;
      const died = [];
      for (let i = particles.length - 1; i >= 0; i--) {
        const p = particles[i];
        p.age += dt;
        if (p.age >= p.life) { died.push(p); particles.splice(i, 1); }
      }
      const born = context.emit === false ? [] : emit(dt, context);
      for (const p of particles) {
        const life = Math.min(1, p.age / p.life);
        let alpha = p.baseAlpha, size = p.baseSize;
        let color = p.baseColor;
        info.operators.forEach((op, index) => {
          const own = p.per[index];
          switch (op.name) {
            case 'movement': {
              p.vx += op.gravity[0] * dt; p.vy += op.gravity[1] * dt; p.vz += op.gravity[2] * dt;
              if (op.drag) { const k = Math.max(0, 1 - op.drag * dt); p.vx *= k; p.vy *= k; p.vz *= k; }
              p.x += p.vx * dt; p.y += p.vy * dt; p.z += p.vz * dt;
              break;
            }
            case 'angularmovement': {
              p.ax += op.force[0] * dt; p.ay += op.force[1] * dt; p.az += op.force[2] * dt;
              if (op.drag) { const k = Math.max(0, 1 - op.drag * dt); p.ax *= k; p.ay *= k; p.az *= k; }
              p.rx += p.ax * dt; p.ry += p.ay * dt; p.rz += p.az * dt;
              break;
            }
            case 'alphafade':
              if (op.fadeIn > 0 && life < op.fadeIn) alpha *= life / op.fadeIn;
              else if (life > op.fadeOut) alpha *= op.fadeOut >= 1 ? 1 : 1 - (life - op.fadeOut) / (1 - op.fadeOut);
              break;
            case 'sizechange': size *= ramp(life, op.start, op.end, op.from, op.to); break;
            case 'alphachange': alpha *= ramp(life, op.start, op.end, op.from, op.to); break;
            case 'colorchange': color = color.map((c, i) => c * ramp(life, op.start, op.end, op.from[i], op.to[i])); break;
            case 'oscillatealpha': alpha *= 1 - own.s * (0.5 + 0.5 * Math.sin(TAU * own.f * p.age + own.ph)); break;
            case 'oscillatesize': size *= 1 - own.s * (0.5 + 0.5 * Math.sin(TAU * own.f * p.age + own.ph)); break;
            case 'oscillateposition': {
              const now = [0, 1, 2].map(i => op.mask[i] * own.s[i] * Math.sin(TAU * own.f[i] * p.age + own.ph[i]));
              p.x += now[0] - own.last[0]; p.y += now[1] - own.last[1]; p.z += now[2] - own.last[2];
              own.last = now;
              break;
            }
            case 'turbulence': {
              const t = time * op.timeScale + own.ph;
              const [nx, ny, nz] = noise3(p.x * op.scale, p.y * op.scale, p.z * op.scale + t);
              p.vx += nx * op.mask[0] * own.speed * dt;
              p.vy += ny * op.mask[1] * own.speed * dt;
              p.vz += nz * op.mask[2] * own.speed * dt;
              break;
            }
            case 'vortex': {
              const c = controlPoint(op.controlPoint, context);
              const dx = p.x - c[0] - op.offset[0], dy = p.y - c[1] - op.offset[1];
              const distance = Math.hypot(dx, dy);
              if (distance < 1e-6) break;
              const k = distance <= op.distanceInner ? 0 : distance >= op.distanceOuter ? 1 : (distance - op.distanceInner) / Math.max(1e-6, op.distanceOuter - op.distanceInner);
              const speed = lerp(op.speedInner, op.speedOuter, k) * (op.axis[2] < 0 ? -1 : 1);
              p.x += (-dy / distance) * speed * dt;
              p.y += (dx / distance) * speed * dt;
              break;
            }
            case 'controlpointattract': {
              const c = controlPoint(op.controlPoint, context);
              const dx = c[0] + op.origin[0] - p.x, dy = c[1] + op.origin[1] - p.y, dz = c[2] + op.origin[2] - p.z;
              const distance = Math.hypot(dx, dy, dz);
              if (distance < 1e-6 || distance > op.threshold) break;
              p.vx += (dx / distance) * op.scale * dt;
              p.vy += (dy / distance) * op.scale * dt;
              p.vz += (dz / distance) * op.scale * dt;
              break;
            }
          }
        });
        p.alpha = Math.max(0, Math.min(1, alpha));
        p.size = Math.max(0, size);
        [p.r, p.g, p.b] = color;
        if (info.animation !== 'randomframe' && frames.length > 1) {
          p.frame = Math.min(frames.length - 1, Math.floor(((life * info.sequence) % 1) * frames.length));
        }
      }
      return { born, died };
    }

    // The living particles as rows of INSTANCE numbers, ready to draw.
    function rows(into) {
      const needed = particles.length * INSTANCE;
      const data = into && into.length >= needed ? into : new Float32Array(Math.max(needed, INSTANCE * 64));
      const r = info.renderer;
      let i = 0;
      for (const p of particles) {
        if (p.alpha <= 0.001 || p.size <= 0) continue;
        const frame = frames[p.frame] ?? frames[0];
        let tx = 0, ty = 0;
        if (r.trail) {
          const speed = Math.hypot(p.vx, p.vy);
          if (speed > 1e-6) {
            const length = Math.max(r.minLength, Math.min(speed * r.length, r.maxLength));
            tx = (p.vx / speed) * length; ty = (p.vy / speed) * length;
          }
        }
        data.set([p.x, p.y, p.z, p.size, p.rz, p.r, p.g, p.b, p.alpha, frame[0], frame[1], frame[2], frame[3], tx, ty, 0], i);
        i += INSTANCE;
      }
      return { data, count: i / INSTANCE };
    }

    // The living particles as four corners each (CORNER numbers a corner), for a material's own shader.
    function corners(into) {
      const needed = particles.length * CORNER * 4;
      const data = into && into.length >= needed ? into : new Float32Array(Math.max(needed, CORNER * 4 * 64));
      let i = 0;
      for (const p of particles) {
        if (p.alpha <= 0.001 || p.size <= 0) continue;
        const life = Math.min(1, p.age / p.life);
        for (const [u, v] of CORNER_UV) {
          data.set([p.x, p.y, p.z, u, v, p.rz, p.size, p.rx, p.ry, p.r, p.g, p.b, p.alpha, p.vx, p.vy, p.vz, life], i);
          i += CORNER;
        }
      }
      return { data, count: i / (CORNER * 4) };
    }

    return { info, particles, update, burst, rows, corners, get time() { return time; } };
  }

  // A sprite sheet's frames as texture rectangles [u0, v0, u1, v1]; `sprite.frames` are
  // [image, time, x, y, width, w2, h2, height] in pixels of the whole texture (or already fractions of it).
  function spriteRects(sprite, width, height) {
    const list = Array.isArray(sprite?.frames) ? sprite.frames : [];
    const fractions = list.every(frame => frame.slice(2).every(value => Math.abs(Number(value)) <= 1.0001));
    const [sw, sh] = fractions ? [1, 1] : [width, height];
    return list.map(frame => {
      const [, , x, y, w] = frame.map(Number);
      const h = Number(frame[7]) || Number(frame[6]) || w;
      return [x / sw, y / sh, (x + w) / sw, (y + h) / sh];
    }).filter(rect => rect.every(Number.isFinite));
  }

  scene.particles = { INSTANCE, CORNER, CORNER_LAYOUT, parse, create, overrides, spriteRects, noise, randomSource, ramp };
})();
