// Spark's Wallpaper Engine scene player: physics of puppet bones.
//
// In Wallpaper Engine's puppet editor a bone can be simulated: hair, a tail or a ribbon that lags
// behind and swings back when the bones above it move, or that hangs and swings with gravity. Each
// bone of the skeleton (`MDLS`, see models.js) keeps its settings as JSON, with the editor's short
// keys: `se` spring, `re` rigid, `ik` inverse kinematics; `r` rotation, with stiffness `rs`,
// friction `rf` and inertia `ri`; `t` translation, with `ts`, `tf`, `ti` and the largest distance
// `tm`; `ge` gravity, its direction `gd` and the tip's mass `m`; the tip's size `s` and direction
// `a` (for a bone without children); `la` limits the angle between `lamin` and `lamax`.
//
// Spark simulates the tip of each such bone as a point: a spring pulls it to where the animation
// puts it (spring), or nothing does (rigid), friction slows it, and gravity and the scene's wind
// push it. The bone then turns towards the point (rotation) or moves by it (translation), on top of
// its animation.
//
// A bone with `ik` ends a kinematic chain of `ikd` bones above it. With inverse kinematics the
// animation puts the bone where the limb must reach (a hand, a foot) and the bones of the chain
// turn so that it does; as a rope (`ikm` "rope") the chain hangs and swings from its top, its end
// held where the animation puts it or free (`ikfe`). The rotation limits of the bones inside a
// chain (`ikce`) are not applied.
(() => {
  const scene = (globalThis.SparkScene ??= {});
  // Wallpaper Engine's defaults for a new bone (its editor's `makeDefaultPhysicsConstraintSettings`).
  const DEFAULTS = {
    se: false, re: false, ik: false, ikce: false,
    r: true, rs: 200, rf: 20, ri: 30, raz: true,
    t: false, ts: 200, tf: 20, ti: 30, tax: true, tay: true, tm: 200,
    ge: false, gd: '0 -1 0', m: 20, s: 0, a: '1 0 0',
    la: false, lamin: '0 0 -3.14159265358', lamax: '0 0 3.14159265358',
    ikd: 2, ikm: '', ikfe: false,
  };
  // Pixels per second squared of gravity on a rope, and of wind for each unit of its strength.
  const ROPE_GRAVITY = 980, WIND = 300;
  // Pixels per second squared of gravity for each unit of the tip's mass.
  const GRAVITY = 50;
  // The length of a bone without children whose tip has no size.
  const TIP = 100;
  // The simulation advances in small steps, and never more than this at once (a tab that slept).
  const STEP = 1 / 120, LONGEST = 0.1;

  function numbers(value, count) {
    const list = String(value ?? '').trim().split(/\s+/).map(Number);
    return Array.from({ length: count }, (_, k) => (Number.isFinite(list[k]) ? list[k] : 0));
  }
  const number = (value, fallback) => (Number.isFinite(Number(value)) ? Number(value) : fallback);

  // What a bone's settings ask for, or null when the bone is not simulated. Throws for settings
  // Spark cannot follow.
  function settingsOf(text) {
    if (text == null || !String(text).trim()) return null;
    let raw;
    try { raw = JSON.parse(text); } catch { throw new Error('its physics settings are not valid JSON'); }
    if (!raw || typeof raw !== 'object') return null;
    const s = { ...DEFAULTS, ...raw };
    if (s.ikce && !s.ik) throw new Error('the rotation limits of bones inside a kinematic chain are not applied');
    if (s.ik) {
      const [gx, gy] = numbers(s.gd, 2);
      const g = Math.hypot(gx, gy);
      return {
        chain: true,
        rope: String(s.ikm).toLowerCase() === 'rope',
        depth: Math.max(1, Math.min(6, Math.round(number(s.ikd, 2)))),
        free: Boolean(s.ikfe),
        gravity: s.ge && g > 0 ? [(gx / g) * ROPE_GRAVITY, (gy / g) * ROPE_GRAVITY] : [0, 0],
        // Of the rope's speed, the share lost each step.
        friction: Math.max(0, Math.min(0.99, number(s.tf, 20) / 100)),
      };
    }
    if (!s.se && !s.re) return null;
    // Rotation when asked for (and around the axis a flat scene turns on), else translation.
    const rotate = Boolean(s.r) && s.raz !== false;
    const move = !rotate && Boolean(s.t);
    if (!rotate && !move) return null;
    const [gx, gy] = numbers(s.gd, 2);
    const g = Math.hypot(gx, gy);
    const mass = Math.max(0, number(s.m, 20));
    return {
      chain: false,
      spring: Boolean(s.se),
      rotate,
      axes: rotate ? [true, true] : [s.tax !== false, s.tay !== false],
      stiffness: Math.max(0, number(rotate ? s.rs : s.ts, 200)),
      friction: Math.max(0, number(rotate ? s.rf : s.tf, 20)),
      inertia: Math.max(1, number(rotate ? s.ri : s.ti, 30)) / 30,
      gravity: s.ge && g > 0 ? [(gx / g) * mass * GRAVITY, (gy / g) * mass * GRAVITY] : [0, 0],
      limits: s.la ? [numbers(s.lamin, 3)[2], numbers(s.lamax, 3)[2]].sort((a, b) => a - b) : null,
      distance: Math.max(0, number(s.tm, 200)),
      tip: { size: Math.max(0, number(s.s, 0)), direction: numbers(s.a, 2) },
    };
  }

  const wrap = angle => Math.atan2(Math.sin(angle), Math.cos(angle));
  const apply = (m, [x, y]) => [m[0] * x + m[4] * y + m[12], m[1] * x + m[5] * y + m[13]];

  // The wind of a scene's settings at `time` seconds, as a push (pixels per second squared): its
  // direction (a vector, or an angle in radians), its strength, and gusts that come and go.
  function windAt(enabled, strength, direction, time) {
    if (!enabled) return [0, 0];
    const list = String(direction ?? '').trim().split(/\s+/).map(Number).filter(Number.isFinite);
    let [x, y] = list.length >= 2 ? list : list.length === 1 ? [Math.cos(list[0]), Math.sin(list[0])] : [1, 0];
    const length = Math.hypot(x, y) || 1;
    const gust = 0.75 + 0.15 * Math.sin(time * 1.3) + 0.1 * Math.sin(time * 3.7 + 1);
    const push = number(strength, 1) * WIND * gust;
    return [(x / length) * push, (y / length) * push];
  }

  // The simulation of a puppet's bones (a rig from models.js), or null when none is simulated.
  // `problems` lists the bones whose settings could not be followed (they keep their animation).
  // `wind` (a push, see windAt) may be changed between frames.
  function create(rig, problems = []) {
    const bones = rig.bones.map((bone, i) => {
      let settings = null;
      try { settings = settingsOf(bone.simulation); } catch (error) { problems.push(`bone ${bone.name || i}: ${error.message}`); }
      if (!settings) return null;
      if (settings.chain) {
        // The bones above it, nearest first.
        const above = [];
        for (let at = bone.parent; at >= 0 && above.length < settings.depth; at = rig.bones[at].parent) above.push(at);
        if (!above.length) { problems.push(`bone ${bone.name || i}: its kinematic chain has no bones above it`); return null; }
        if (above.length < settings.depth) problems.push(`bone ${bone.name || i}: its kinematic chain is longer than the bones above it (${above.length} used)`);
        return { settings, above, rest: [bone.matrix[12], bone.matrix[13]], state: null };
      }
      // The tip is where the bone's first child starts, or the bone's own tip.
      const child = rig.bones.find(other => other.parent === i);
      let direction = child ? [child.matrix[12], child.matrix[13]] : settings.tip.direction;
      let length = child ? Math.hypot(direction[0], direction[1]) : settings.tip.size || TIP;
      if (!(length > 0)) { direction = [1, 0]; length = settings.tip.size || TIP; }
      const unit = Math.hypot(direction[0], direction[1]) || 1;
      return { settings, tip: [(direction[0] / unit) * length, (direction[1] / unit) * length], length, state: null };
    });
    if (!bones.some(Boolean)) return null;

    // Moves one bone's place (position, angles, scale, relative to its parent, as models.js keeps
    // it) by its simulation over `seconds`. `parentWorld` is the parent's matrix (null for a root).
    function adjust(i, place, parentWorld, seconds) {
      const bone = bones[i];
      if (!bone || bone.settings.chain) return place;
      const models = scene.models;
      const local = models.compose(place);
      const world = parentWorld ? models.multiply(parentWorld, local) : local;
      const joint = [world[12], world[13]];
      const target = apply(world, bone.tip);
      const s = bone.settings;
      const state = (bone.state ??= { point: target.slice(), speed: [0, 0] });
      let left = Math.min(Math.max(Number(seconds) || 0, 0), LONGEST);
      while (left > 1e-6) {
        const h = Math.min(STEP, left);
        left -= h;
        for (let k = 0; k < 2; k++) {
          const pull = s.spring ? s.stiffness * (target[k] - state.point[k]) : 0;
          const push = (pull - s.friction * state.speed[k]) / s.inertia + s.gravity[k] + simulation.wind[k];
          state.speed[k] += push * h;
          state.point[k] += state.speed[k] * h;
        }
        if (s.rotate) {
          // The tip stays at the bone's length from its joint: only its turn is free.
          const dx = state.point[0] - joint[0], dy = state.point[1] - joint[1];
          const d = Math.hypot(dx, dy) || 1;
          const n = [dx / d, dy / d];
          state.point = [joint[0] + n[0] * bone.length, joint[1] + n[1] * bone.length];
          const along = state.speed[0] * n[0] + state.speed[1] * n[1];
          state.speed = [state.speed[0] - along * n[0], state.speed[1] - along * n[1]];
        } else {
          const off = [state.point[0] - target[0], state.point[1] - target[1]];
          const d = Math.hypot(off[0], off[1]);
          if (d > s.distance) state.point = [target[0] + (off[0] / d) * s.distance, target[1] + (off[1] / d) * s.distance];
        }
      }
      const next = place.slice();
      if (s.rotate) {
        let turn = wrap(Math.atan2(state.point[1] - joint[1], state.point[0] - joint[0]) - Math.atan2(target[1] - joint[1], target[0] - joint[0]));
        if (s.limits) {
          const kept = Math.min(Math.max(turn, s.limits[0]), s.limits[1]);
          if (kept !== turn) {
            // At its limit the tip stops there.
            const angle = Math.atan2(target[1] - joint[1], target[0] - joint[0]) + kept;
            state.point = [joint[0] + Math.cos(angle) * bone.length, joint[1] + Math.sin(angle) * bone.length];
            state.speed = [0, 0];
            turn = kept;
          }
        }
        // A parent turned over (a negative scale) turns its children the other way.
        const flipped = parentWorld && parentWorld[0] * parentWorld[5] - parentWorld[1] * parentWorld[4] < 0;
        next[5] += flipped ? -turn : turn;
      } else {
        let [dx, dy] = [state.point[0] - target[0], state.point[1] - target[1]];
        if (parentWorld) {
          // From the scene's directions to the parent's.
          const [a, b, c, d] = [parentWorld[0], parentWorld[1], parentWorld[4], parentWorld[5]];
          const det = a * d - b * c || 1;
          [dx, dy] = [(d * dx - c * dy) / det, (a * dy - b * dx) / det];
        }
        if (s.axes[0]) next[0] += dx;
        if (s.axes[1]) next[1] += dy;
      }
      return next;
    }
    // Bends the kinematic chains once every bone has its place: `places` (changed here) and `world`
    // (their matrices) as models.js works them out. True when a place changed.
    function solve(places, world, seconds) {
      let changed = false;
      bones.forEach((bone, e) => {
        if (!bone?.settings.chain) return;
        const s = bone.settings;
        const top = bone.above.length - 1;
        const at = index => [world[index][12], world[index][13]];
        // The chain's joints from its top, and where its end hangs from the last of them.
        const joints = bone.above.slice().reverse().map(at);
        const last = world[bone.above[0]];
        const reach = [last[0] * bone.rest[0] + last[4] * bone.rest[1], last[1] * bone.rest[0] + last[5] * bone.rest[1]];
        const before = [...joints, [joints[top][0] + reach[0], joints[top][1] + reach[1]]];
        const lengths = before.slice(1).map((point, k) => Math.hypot(point[0] - before[k][0], point[1] - before[k][1]));
        const goal = at(e);
        let points;
        if (s.rope) points = rope(bone, before, lengths, goal, seconds);
        else points = reach2(before, lengths, goal);
        // Each bone of the chain turns by how much its link turned, less what the bones above it turned.
        let turned = 0;
        for (let k = 0; k <= top; k++) {
          const was = Math.atan2(before[k + 1][1] - before[k][1], before[k + 1][0] - before[k][0]);
          const now = Math.atan2(points[k + 1][1] - points[k][1], points[k + 1][0] - points[k][0]);
          const turn = wrap(now - was);
          const index = bone.above[top - k];
          places[index] = places[index].slice();
          places[index][5] += turn - turned;
          turned = turn;
        }
        // The end bone sits at the end of the chain, facing as its animation has it.
        places[e] = places[e].slice();
        places[e][0] = bone.rest[0];
        places[e][1] = bone.rest[1];
        places[e][5] -= turned;
        changed = true;
      });
      return changed;
    }
    // The joints of a chain bent to reach `goal` (FABRIK), its top kept where it is.
    function reach2(before, lengths, goal) {
      const points = before.map(point => point.slice());
      const n = points.length - 1, base = points[0].slice();
      const toward = (from, to, length) => {
        const dx = to[0] - from[0], dy = to[1] - from[1];
        const d = Math.hypot(dx, dy) || 1;
        return [from[0] + (dx / d) * length, from[1] + (dy / d) * length];
      };
      for (let round = 0; round < 12; round++) {
        points[n] = goal.slice();
        for (let k = n - 1; k >= 0; k--) points[k] = toward(points[k + 1], points[k], lengths[k]);
        points[0] = base.slice();
        for (let k = 1; k <= n; k++) points[k] = toward(points[k - 1], points[k], lengths[k - 1]);
        if (Math.hypot(points[n][0] - goal[0], points[n][1] - goal[1]) < 0.01) break;
      }
      return points;
    }
    // The joints of a rope after `seconds`: each moves on with its speed, gravity and the wind, its
    // links keep their lengths, its top follows the chain's, and its end the goal unless it is free.
    function rope(bone, before, lengths, goal, seconds) {
      const s = bone.settings;
      if (bone.state?.points.length !== before.length) bone.state = { points: before.map(point => point.slice()), last: before.map(point => point.slice()) };
      const { points, last } = bone.state;
      const n = points.length - 1;
      let left = Math.min(Math.max(Number(seconds) || 0, 0), LONGEST);
      while (left > 1e-6) {
        const h = Math.min(STEP, left);
        left -= h;
        for (let k = 1; k <= n; k++) {
          for (let c = 0; c < 2; c++) {
            const speed = (points[k][c] - last[k][c]) * (1 - s.friction);
            last[k][c] = points[k][c];
            points[k][c] += speed + (s.gravity[c] + simulation.wind[c]) * h * h;
          }
        }
        for (let round = 0; round < 8; round++) {
          points[0] = before[0].slice();
          if (!s.free) points[n] = goal.slice();
          for (let k = 0; k < n; k++) {
            const a = points[k], b = points[k + 1];
            const dx = b[0] - a[0], dy = b[1] - a[1];
            const d = Math.hypot(dx, dy) || 1;
            const off = (d - lengths[k]) / d;
            // A held end does not move; otherwise both ends of the link share the correction.
            const heldA = k === 0, heldB = k + 1 === n && !s.free;
            const shareA = heldA ? 0 : heldB ? 1 : 0.5, shareB = heldB ? 0 : heldA ? 1 : 0.5;
            a[0] += dx * off * shareA; a[1] += dy * off * shareA;
            b[0] -= dx * off * shareB; b[1] -= dy * off * shareB;
          }
        }
      }
      points[0] = before[0].slice();
      return points.map(point => point.slice());
    }
    const simulation = {
      bones, adjust, solve, wind: [0, 0],
      reset() { bones.forEach(bone => { if (bone) bone.state = null; }); },
    };
    return simulation;
  }

  scene.physics = { settingsOf, create, windAt, DEFAULTS };
})();
