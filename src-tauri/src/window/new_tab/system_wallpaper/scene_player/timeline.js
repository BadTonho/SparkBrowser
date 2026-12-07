// Spark's Wallpaper Engine scene player: timeline animations of scene values.
//
// A value of an object (its place, size, opacity, color, an effect's setting...) may carry an
// `animation`: one channel of keys per component (`c0`, `c1`, `c2`...), each key at a frame with its
// value and the handles of its curve (`back` and `front`, in frames and in the value's units), and
// options: frames per second, length in frames, and whether it loops, plays once or goes back and
// forth. A relative animation adds to the value instead of replacing it.
(() => {
  const scene = (globalThis.SparkScene ??= {});

  // The keys of one channel, in order of frame.
  function keysOf(channel) {
    return (Array.isArray(channel) ? channel : [])
      .map(key => ({
        frame: Number(key?.frame) || 0,
        value: Number(key?.value) || 0,
        back: key?.back?.enabled === false ? null : { x: Number(key?.back?.x) || 0, y: Number(key?.back?.y) || 0 },
        front: key?.front?.enabled === false ? null : { x: Number(key?.front?.x) || 0, y: Number(key?.front?.y) || 0 },
      }))
      .sort((a, b) => a.frame - b.frame);
  }

  // A point of the cubic curve from `a` to `b` through their handles, at frame `frame`.
  function between(a, b, frame) {
    const span = b.frame - a.frame;
    if (span <= 0) return b.value;
    // Handles never reach past the other key, so the curve keeps going forward in time. A key without
    // a handle goes straight towards the other one.
    const rise = (b.value - a.value) / 3;
    const x1 = a.frame + (a.front ? Math.min(span, Math.max(0, a.front.x)) : span / 3);
    const y1 = a.value + (a.front ? a.front.y : rise);
    const x2 = b.frame - (b.back ? Math.min(span, Math.max(0, -b.back.x)) : span / 3);
    const y2 = b.value + (b.back ? b.back.y : -rise);
    const at = (p0, p1, p2, p3, t) => {
      const u = 1 - t;
      return u * u * u * p0 + 3 * u * u * t * p1 + 3 * u * t * t * p2 + t * t * t * p3;
    };
    // The curve's time is not the frame: find where it reaches `frame` (it only moves forward).
    let low = 0, high = 1;
    for (let i = 0; i < 32; i++) {
      const mid = (low + high) / 2;
      if (at(a.frame, x1, x2, b.frame, mid) < frame) low = mid;
      else high = mid;
    }
    return at(a.value, y1, y2, b.value, (low + high) / 2);
  }

  // The value of one channel at `frame` (already inside the animation's length).
  function channelAt(keys, frame, length, wrap) {
    if (!keys.length) return null;
    if (keys.length === 1) return keys[0].value;
    const first = keys[0], last = keys[keys.length - 1];
    if (frame <= first.frame) {
      // A looping animation that wraps goes from its last key back to its first.
      return wrap ? between({ ...last, frame: last.frame - length }, first, frame) : first.value;
    }
    if (frame >= last.frame) return wrap ? between(last, { ...first, frame: first.frame + length }, frame) : last.value;
    for (let i = 1; i < keys.length; i++) {
      if (frame <= keys[i].frame) return between(keys[i - 1], keys[i], frame);
    }
    return last.value;
  }

  // An animation ready to play: `at(seconds)` gives its components (a list, null for a component
  // without keys), and it can be paused, played and stopped by a script.
  function create(animation) {
    const options = animation?.options ?? {};
    const fps = Number(options.fps) > 0 ? Number(options.fps) : 30;
    const length = Math.max(1, Number(options.length) || 1);
    const mode = String(options.mode ?? 'loop').toLowerCase();
    const wrap = mode === 'loop' && options.wraploop === true;
    const channels = [];
    for (let i = 0; Object.prototype.hasOwnProperty.call(animation ?? {}, `c${i}`); i++) channels.push(keysOf(animation[`c${i}`]));
    let playing = options.startpaused !== true;
    let frame = 0;
    let rate = 1;
    const frameAt = () => {
      if (mode === 'loop') return ((frame % length) + length) % length;
      if (mode === 'mirror') {
        const turn = ((frame % (2 * length)) + 2 * length) % (2 * length);
        return turn > length ? 2 * length - turn : turn;
      }
      return Math.min(Math.max(frame, 0), length);
    };
    return {
      relative: animation?.relative === true,
      // Moves the animation on by `seconds` and gives its components there.
      step(seconds) {
        if (playing) {
          frame += seconds * fps * rate;
          if (mode === 'single' && frame >= length) { frame = length; playing = false; }
        }
        return channels.map(keys => channelAt(keys, frameAt(), length, wrap));
      },
      play() { if (mode === 'single' && frame >= length) frame = 0; playing = true; },
      pause() { playing = false; },
      stop() { playing = false; frame = 0; },
      isPlaying: () => playing,
      getFrame: () => frameAt(),
      setFrame(value) { frame = Number(value) || 0; },
      setRate(value) { rate = Number(value) || 0; },
      get length() { return length; },
      get fps() { return fps; },
    };
  }

  // The value an animation gives over `base` (a number or a list of numbers).
  function apply(base, components, relative) {
    const list = Array.isArray(base) ? base.slice() : [Number(base) || 0];
    components.forEach((value, i) => {
      if (value == null || i >= Math.max(list.length, components.length)) return;
      list[i] = relative ? (Number(list[i]) || 0) + value : value;
    });
    return Array.isArray(base) || list.length > 1 ? list : list[0];
  }

  scene.timeline = { create, apply, keysOf, between };
})();
