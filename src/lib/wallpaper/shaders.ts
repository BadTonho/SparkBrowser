/** GLSL ES 1.00 (WebGL 1 and 2) for the looks. Every look is `COMMON` + its own `lookValue` + `POST`:
 *  the look gives a 0..1 value, the shared tail maps it through the gradient strip, then grades, tones,
 *  vignettes, grains and optionally dithers it. A look's controls arrive in `u_p0..u_p7`, in the order
 *  they are listed in `looks.ts`. */
export const VERTEX_SHADER = `
attribute vec2 a_position;
void main() { gl_Position = vec4(a_position, 0.0, 1.0); }
`;

const COMMON = `
precision highp float;
uniform vec2 u_res;
uniform float u_phase;      // look time: grows with the look's speed and direction
uniform float u_clock;      // real seconds, for twinkling and animated grain
uniform sampler2D u_lut;
uniform float u_p0, u_p1, u_p2, u_p3, u_p4, u_p5, u_p6, u_p7;
uniform float u_bias, u_sharp;
uniform float u_bright, u_gcontrast, u_sat;
uniform float u_exposure, u_aces, u_vignette;
uniform float u_grainType, u_grainAmount, u_grainSize, u_grainColor, u_grainMid, u_seed, u_grainAnimate;
uniform float u_dither, u_dpr;

float hash21(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = hash21(i), b = hash21(i + vec2(1.0, 0.0)), c = hash21(i + vec2(0.0, 1.0)), d = hash21(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
// Fractal noise. \`billow\` goes from smooth clouds (0) to puffy, folded ones.
float fbm(vec2 p, float billow) {
  float sum = 0.0, amp = 0.5;
  mat2 rot = mat2(0.8, -0.6, 0.6, 0.8);
  for (int i = 0; i < 6; i++) {
    float n = noise(p);
    n = mix(n, abs(2.0 * n - 1.0), clamp(billow * 0.5, 0.0, 1.0));
    sum += amp * n;
    p = rot * p * 2.03 + 17.0;
    amp *= 0.5;
  }
  return sum;
}
// One layer of stars on a jittered grid. \`density\` is the share of cells that hold a star.
float starLayer(vec2 uv, float cells, float seed, float density, float size, float twinkle) {
  vec2 g = uv * cells, id = floor(g), f = fract(g) - 0.5;
  float h = hash21(id + seed);
  vec2 offset = (vec2(hash21(id + 3.1 + seed), hash21(id + 7.7 + seed)) - 0.5) * 0.7;
  float keep = step(1.0 - clamp(density, 0.0, 0.7), h);
  float radius = mix(0.04, 0.14, fract(h * 13.7)) * size;
  float d = length(f - offset);
  float wave = sin(u_clock * (1.5 + fract(h * 7.1) * 3.0) + h * 50.0);
  float flicker = 1.0 - twinkle * 0.5 * (1.0 + wave);
  float core = smoothstep(radius, 0.0, d);
  float halo = smoothstep(radius * 3.0, 0.0, d) * 0.25;
  return keep * (core + halo) * flicker * (0.5 + fract(h * 29.3));
}
mat2 rotation(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
`;

/** Nebula: domain-warped clouds plus a star field. p0 scale, p1 billow, p2 contrast, p3 stars, p4 angle
 *  (the way the clouds drift, in degrees). */
const NEBULA = `
float nebulaStars(vec2 uv) {
  float total = 0.0;
  for (int layer = 0; layer < 2; layer++) {
    float cells = 55.0 + float(layer) * 70.0;
    vec2 g = uv * cells, id = floor(g), f = fract(g) - 0.5;
    float h = hash21(id + float(layer) * 17.0);
    vec2 offset = (vec2(hash21(id + 3.1), hash21(id + 7.7)) - 0.5) * 0.6;
    float size = mix(0.03, 0.1, fract(h * 13.7));
    float twinkle = 0.65 + 0.35 * sin(u_clock * 2.0 + h * 40.0);
    float threshold = 1.0 - clamp(u_p3, 0.0, 4.0) * 0.025;
    total += step(threshold, h) * smoothstep(size, 0.0, length(f - offset)) * twinkle;
  }
  return total;
}
float lookValue(vec2 uv) {
  vec2 p = uv * u_p0;
  float t = u_phase;
  mat2 way = rotation(radians(u_p4));
  vec2 q = vec2(fbm(p + way * vec2(0.0, t * 0.6), u_p1), fbm(p + vec2(5.2, 1.3) - way * vec2(t * 0.5, 0.0), u_p1));
  float cloud = fbm(p + 2.0 * q + way * vec2(t * 0.25, -t * 0.15), u_p1);
  cloud = clamp((cloud - 0.5) * u_p2 + 0.5, 0.0, 1.0);
  return clamp(cloud + nebulaStars(uv) * 0.85, 0.0, 1.0);
}
`;

/** Space: stars in depth, each layer coming toward the viewer at its own speed, over a soft glow.
 *  p0 density, p1 size, p2 twinkle, p3 depth (how much the layers differ in speed), p4 glow, p5 sway
 *  (the whole field drifts side to side). */
const SPACE = `
float lookValue(vec2 uv) {
  uv += vec2(sin(u_phase * 0.9), cos(u_phase * 0.6) * 0.6) * 0.06 * u_p5;
  float total = 0.0;
  for (int i = 0; i < 5; i++) {
    float layer = float(i);
    float speed = 0.08 * (0.6 + layer * 0.25 * u_p3 + 0.2);
    // z runs 0..1 and starts over; a star grows and brightens as it gets close, and fades at both ends.
    float z = fract(u_phase * speed + layer / 5.0);
    float cells = mix(34.0, 6.0, z * z);
    float fade = smoothstep(0.0, 0.12, z) * smoothstep(1.0, 0.82, z);
    total += starLayer(uv + layer * 3.7, cells, layer * 13.0, u_p0 * 0.06, u_p1 * (0.7 + z), u_p2) * fade;
  }
  float glow = fbm(uv * 1.4 + vec2(u_phase * 0.02, 0.0), 0.3);
  return clamp(glow * u_p4 * 0.45 + total * 0.9, 0.0, 1.0);
}
`;

/** Galaxy: spiral arms broken into filaments and star clusters, crossed by lanes of dust, around a
 *  glowing core. p0 arms, p1 twist, p2 core, p3 dust, p4 stars, p5 tilt (how much the disc is seen from
 *  the side), p6 breathing (the spiral slowly tightens and loosens). Positive phase turns it clockwise. */
const GALAXY = `
float lookValue(vec2 uv) {
  vec2 view = rotation(-0.42) * uv * 1.1;
  vec2 flat_ = vec2(view.x, view.y / mix(1.0, 0.34, u_p5));
  vec2 p = rotation(-u_phase * 0.12) * flat_;
  float r = length(p);
  float angle = atan(p.y, p.x);
  float arms = floor(u_p0 + 0.5);
  // A logarithmic spiral: the angle of the arm depends on the radius.
  float twist = u_p1 + u_p6 * 1.5 * sin(u_phase * 0.35);
  float radial = log(r + 0.07);
  float swirl = angle + twist * 0.5 * radial;
  // Noise bends the arms, so they are not two perfect curves.
  float bend = fbm(p * 4.5 + 3.0, 0.25) - 0.5;
  float wind = swirl * arms + bend * 2.6;
  // Sampled around the spiral, noise comes out stretched along the arms. Going through cosine and
  // sine keeps it free of a seam.
  vec2 around = vec2(cos(swirl), sin(swirl));
  float filament = fbm(around * 4.0 + vec2(radial * 3.2, r * 8.0), 0.45);
  float clumps = fbm(p * 17.0 + 8.0, 0.45);
  float crest = 0.5 + 0.5 * cos(wind);
  float reach = exp(-r * 2.1) * smoothstep(0.02, 0.14, r) * (1.0 - smoothstep(0.5, 0.95, r + bend * 0.25));
  float arm = pow(crest, 1.8) * reach * (0.5 + smoothstep(0.28, 0.72, filament)) * (0.22 + 1.55 * smoothstep(0.24, 0.74, clumps));
  // Fainter spurs between the main arms.
  float spur = pow(0.5 + 0.5 * cos(wind * 2.0 + filament * 5.0), 3.0) * reach * smoothstep(0.4, 0.75, filament);
  float disc = exp(-r * 3.7) * (0.2 + 0.36 * clumps);
  float knots = starLayer(p, 34.0, 41.0, 0.2, 1.5, 0.0) * pow(crest, 3.0) * reach;

  // Dust: thin dark threads along the inner edge of the arms. It dims the light instead of cutting it.
  float lane = pow(0.5 + 0.5 * cos(wind + 1.25), 3.0);
  float thread = smoothstep(0.26, 0.82, fbm(around * 6.5 + vec2(radial * 4.0, r * 7.0), 0.4));
  float dust = clamp(u_p3 * lane * (0.2 + thread * 0.85) * exp(-r * 1.2) * smoothstep(0.035, 0.2, r), 0.0, 0.72);

  float light = (disc + arm * 1.2 + spur * 0.3 + knots * 1.1) * (1.0 - dust);
  // The core is a ball, so tilting the disc flattens it much less.
  float middle = length(vec2(view.x * 0.85, view.y / mix(1.0, 0.68, u_p5)));
  float bulge = u_p2 * (exp(-middle * middle * 520.0) * 1.9 + exp(-middle * 15.0) * 0.95);
  light += bulge * (1.0 - dust * 0.55);
  // A soft shoulder: the core grows brighter gradually instead of turning into a flat white shape.
  float value = 1.0 - exp(-light * 1.3);

  float grain = starLayer(p, 130.0, 5.0, u_p4 * 0.28, 1.3, 0.3) * (arm * 1.3 + disc * 1.1 + reach * 0.2);
  grain += starLayer(p, 62.0, 17.0, u_p4 * 0.07, 0.8, 0.5) * (arm * 1.2 + reach * 0.18);
  float sky = starLayer(uv, 38.0, 23.0, u_p4 * 0.06, 0.85, 0.6) * 0.95 + starLayer(uv, 100.0, 31.0, u_p4 * 0.09, 1.0, 0.2) * 0.48;
  value += grain * (1.0 - dust * 0.6) + sky * (1.0 - value);
  return clamp(value, 0.0, 1.0);
}
`;

/** Ocean: water seen from above, with a moving net of light and foam on the crests.
 *  p0 scale, p1 swell, p2 caustics, p3 foam, p4 angle (the way the current runs, in degrees). */
const OCEAN = `
// Distance between the two nearest of a grid of wandering points: thin bright lines where it is small.
float waterCells(vec2 p, float t) {
  vec2 i = floor(p), f = fract(p);
  float first = 8.0, second = 8.0;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 cell = vec2(float(x), float(y)), id = i + cell;
      vec2 seed = vec2(hash21(id), hash21(id + 19.19));
      vec2 point = cell + 0.5 + 0.38 * sin(t + 6.2831 * seed) - f;
      float d = dot(point, point);
      if (d < first) { second = first; first = d; } else if (d < second) { second = d; }
    }
  }
  return sqrt(second) - sqrt(first);
}
float lookValue(vec2 uv) {
  mat2 way = rotation(radians(u_p4));
  vec2 p = way * uv * u_p0 * 3.0;
  float t = u_phase;
  p.y += t * 0.35;
  vec2 warp = vec2(fbm(p * 0.7 + vec2(0.0, t * 0.15), 0.2), fbm(p * 0.7 + vec2(4.7, 1.9) - vec2(t * 0.12, 0.0), 0.2)) - 0.5;
  vec2 q = p + warp * 1.6 * u_p1;
  float swell = 0.5 + 0.5 * sin(q.y * 2.1 + q.x * 0.5 + t * 1.3);
  float depth = fbm(q * 0.55, 0.25);
  float net = pow(1.0 - smoothstep(0.0, 0.55, waterCells(q * 1.5, t * 1.1)), 3.0);
  float fine = pow(1.0 - smoothstep(0.0, 0.45, waterCells(q * 2.7 + 7.0, t * 1.6)), 3.0);
  float light = (net * 0.75 + fine * 0.35) * (0.35 + depth);
  float crest = smoothstep(0.62, 0.98, swell * 0.55 + fbm(q * 1.4 - vec2(0.0, t * 0.2), 0.5) * 0.75);
  float foam = crest * smoothstep(0.35, 0.75, fbm(q * 7.0, 1.1)) * u_p3;
  float value = 0.08 + depth * 0.34 + swell * 0.16 * u_p1 + light * 0.36 * u_p2 + foam * 0.75;
  return clamp(value, 0.0, 1.0);
}
`;

/** Sunset: a sun on the horizon of a sea seen in perspective, with its glittering reflection.
 *  p0 sun size, p1 sun height, p2 waves, p3 reflection, p4 clouds, p5 horizon height. */
const SUNSET = `
float sunsetSky(vec2 uv, float horizon, float t) {
  float high = max(uv.y - horizon, 0.0);
  vec2 sun = vec2(0.0, horizon + u_p1);
  float radius = 0.11 * u_p0;
  float d = length(uv - sun);
  float value = mix(0.58, 0.08, smoothstep(0.0, 0.62, high));
  value += exp(-d * 5.5) * 0.3;
  value = mix(value, 1.0, smoothstep(radius + 0.004, radius - 0.004, d));
  // Long thin clouds: dark against the sky, with their edges lit near the sun.
  float cloud = fbm(vec2(uv.x * 1.7 + t * 0.06, high * 9.0 + 3.0), 0.35);
  float cover = smoothstep(0.5, 0.72, cloud) * smoothstep(0.02, 0.12, high) * clamp(u_p4, 0.0, 2.0) * 0.5;
  float lit = 0.22 + 0.5 * exp(-d * 3.0) + (1.0 - smoothstep(0.5, 0.64, cloud)) * 0.2;
  return mix(value, lit, clamp(cover, 0.0, 1.0));
}
float lookValue(vec2 uv) {
  float horizon = u_p5, t = u_phase;
  if (uv.y >= horizon) return clamp(sunsetSky(uv, horizon, t), 0.0, 1.0);
  float depth = horizon - uv.y;
  // Perspective: the same wave looks smaller and flatter the closer it is to the horizon.
  float z = 1.0 / (depth + 0.05);
  vec2 sea = vec2(uv.x * z * 1.4, z * 2.2);
  float calm = smoothstep(0.0, 0.14, depth);
  float wave = (fbm(sea * vec2(1.0, 2.2) + vec2(t * 0.15, t * 1.1), 0.35) - 0.5) * calm;
  float ripple = (noise(sea * vec2(3.0, 7.0) - vec2(t * 0.4, -t * 2.3)) - 0.5) * calm;
  float slope = (wave * 1.3 + ripple * 0.5) * u_p2;
  vec2 mirror = vec2(uv.x + slope * 0.12, horizon + depth * 0.85 + max(slope * 0.18, -depth * 0.8));
  float value = sunsetSky(mirror, horizon, t) * mix(0.75, 0.34, smoothstep(0.0, 0.45, depth));
  value += slope * 0.2;
  // The column of light under the sun, broken into glints.
  float width = 0.11 * u_p0 * (0.7 + depth * 2.6);
  float offset = (uv.x + slope * 0.16) / max(width, 0.01);
  float glint = smoothstep(0.42, 0.78, noise(sea * vec2(5.0, 9.0) + vec2(0.0, t * 3.0)) + wave * 0.6);
  value += exp(-offset * offset) * (0.2 + glint * 0.85) * u_p3 * 0.65;
  value = mix(value, 0.62, exp(-depth * 90.0) * 0.5);
  return clamp(value, 0.0, 1.0);
}
`;

/** Black hole: a dark shadow with a ring of light, a disc of hot gas turning around it, the far side of
 *  that disc bent over and under it, and stars distorted by its gravity.
 *  p0 size, p1 disk, p2 tilt (how much the disc is seen from the side), p3 lensing, p4 glow, p5 stars. */
const BLACKHOLE = `
// Streaks of gas around a circle. Two layers turn at different speeds, so the disc never repeats and
// the pattern never winds itself ever tighter as time goes by.
float gas(float angle, float radius, float t) {
  float a = angle + log(radius) * 2.6 - t * 0.9;
  float first = fbm(vec2(cos(a), sin(a)) * 1.7 + vec2(radius * 3.4, -radius * 2.1), 0.5);
  float b = angle + log(radius) * 1.5 - t * 0.55;
  float second = noise(vec2(cos(b), sin(b)) * 3.1 + vec2(radius * 9.0, radius * 4.0));
  return smoothstep(0.2, 0.85, first) * (0.55 + 0.75 * second);
}
float lookValue(vec2 uv) {
  float size = 0.12 * u_p0, t = u_phase;
  uv = rotation(0.16) * uv;
  float r = length(uv);
  float angle = atan(uv.y, uv.x);
  vec2 bent = uv - uv / max(r, 0.001) * u_p3 * size * size * 1.7 / max(r, size);
  float sky = starLayer(bent, 26.0, 3.0, 0.1 * u_p5, 0.9, 0.35) + starLayer(bent, 55.0, 11.0, 0.08 * u_p5, 0.8, 0.2) * 0.6;
  sky += fbm(bent * 2.0 + 9.0, 0.4) * 0.07;

  // The far side of the disc, bent by gravity into a band above and (fainter) below the shadow.
  float around = r / size;
  float band = smoothstep(1.08, 1.28, around) * (1.0 - smoothstep(1.3, 2.35, around));
  float side = mix(0.42, 1.0, smoothstep(-0.6, 0.8, uv.y / max(r, 0.001)));
  float arc = band * side * (0.35 + gas(angle * 1.0, max(around, 0.2), t) * 0.85) * u_p3 * u_p1;
  float ring = exp(-pow((around - 1.08) / 0.045, 2.0)) * 0.9;
  float glow = exp(-max(around - 1.0, 0.0) * 1.25) * 0.24 * u_p4;

  float outside = smoothstep(0.97, 1.03, around);
  float value = (sky + arc * 0.9 + ring + glow) * outside;

  // The disc itself: its near half passes in front of the shadow, its far half is hidden by it.
  float flatness = mix(0.62, 0.07, u_p2);
  vec2 plane = vec2(uv.x, uv.y / flatness);
  float far = length(plane) / size;
  float ringed = smoothstep(1.35, 1.8, far) * (1.0 - smoothstep(2.3, 4.8, far));
  if (ringed > 0.0) {
    float turn = atan(plane.y, plane.x);
    // The side coming toward the viewer looks brighter.
    float boost = 1.0 + 0.45 * cos(turn);
    float matter = ringed * (0.22 + gas(turn, far, t) * 0.95) * boost * u_p1;
    float visible = max(1.0 - smoothstep(-0.01, 0.02, uv.y), outside);
    float cover = clamp(matter * 1.5, 0.0, 1.0) * visible;
    value = mix(value, min(matter * (1.25 - far * 0.12) + glow, 1.0), cover);
  }
  return clamp(value, 0.0, 1.0);
}
`;

/** Blizzard: layers of snow at different distances, blown by the wind through a moving fog.
 *  p0 density, p1 size, p2 wind (its sign is the side it blows to), p3 gusts, p4 fog. */
const BLIZZARD = `
float lookValue(vec2 uv) {
  float t = u_phase;
  float gust = (noise(vec2(uv.y * 1.6 + t * 0.35, t * 0.25)) - 0.5) * u_p3;
  vec2 drift = vec2(uv.x - t * u_p2 * 0.55, uv.y + t * 0.18);
  float mist = fbm(vec2(drift.x * 1.3 + gust, drift.y * 2.6 + drift.x * u_p2 * 0.35), 0.3);
  float value = 0.1 + mist * 0.42 * u_p4 + (0.5 - uv.y) * 0.1 * u_p4;
  for (int i = 0; i < 6; i++) {
    float layer = float(i), near = layer / 5.0;
    float cells = mix(34.0, 6.0, near);
    float fall = mix(0.16, 0.62, near);
    vec2 p = uv;
    p.x += uv.y * u_p2 * 0.45 + gust * (0.1 + near * 0.22);
    p.x -= t * u_p2 * fall * 1.1;
    p.y += t * fall;
    vec2 g = p * cells + layer * 17.3, id = floor(g), f = fract(g) - 0.5;
    float h = hash21(id + layer * 7.0);
    vec2 offset = (vec2(hash21(id + 3.1), hash21(id + 7.7)) - 0.5) * 0.55;
    offset += vec2(sin(t * (1.5 + h * 2.0) + h * 40.0), cos(t * (1.1 + h) + h * 23.0)) * 0.08 * (0.4 + u_p3);
    vec2 d = f - offset;
    // Flakes stretch along the way they travel when the wind is strong.
    vec2 along = normalize(vec2(u_p2 * 1.1, -1.0));
    float length_ = dot(d, along), across = dot(d, vec2(-along.y, along.x));
    float stretch = 1.0 + min(abs(u_p2), 2.0) * 0.55 * near;
    float distance_ = length(vec2(length_ / stretch, across));
    float radius = mix(0.07, 0.15, fract(h * 13.7)) * u_p1;
    // The nearest flakes are out of focus.
    float soft = mix(0.7, 1.0, near);
    float flake = smoothstep(radius, radius * (1.0 - soft), distance_);
    float keep = step(1.0 - clamp(u_p0 * 0.28, 0.0, 0.85), h);
    value += keep * flake * mix(0.45, 0.8, near) * (1.0 - near * near * 0.35);
  }
  return clamp(value, 0.0, 1.0);
}
`;

/** Rain: drops hitting a wet floor seen in perspective, with splashes, rings and reflected lights.
 *  p0 density, p1 ring size, p2 splash, p3 falling rain, p4 reflections, p5 wind. */
const RAIN = `
const float FLOOR_HORIZON = 0.2;
// The light of a few lamps far away; spread stretches them into the reflections on the floor.
float lamps(float x, float y, float spread) {
  float total = 0.0;
  for (int i = 0; i < 5; i++) {
    float n = float(i);
    float place = (n - 2.0) * 0.36 + (hash21(vec2(n, 4.0)) - 0.5) * 0.22;
    float height = FLOOR_HORIZON + 0.05 + hash21(vec2(n, 9.0)) * 0.16;
    vec2 d = vec2((x - place) / (0.035 + hash21(vec2(n, 2.0)) * 0.03), (y - height) / (0.04 * spread));
    total += exp(-dot(d, d)) * (0.45 + hash21(vec2(n, 6.0)) * 0.55);
  }
  return total;
}
float fallingRain(vec2 uv, float t) {
  float total = 0.0;
  for (int i = 0; i < 3; i++) {
    float layer = float(i);
    vec2 columns = vec2(70.0 - layer * 18.0, 5.0 - layer);
    vec2 p = vec2(uv.x - uv.y * u_p5 * 0.3, uv.y + t * (1.5 + layer * 0.55));
    vec2 g = p * columns;
    g.y += hash21(vec2(floor(g.x), layer * 31.0)) * 7.0;
    vec2 id = floor(g), f = fract(g);
    float h = hash21(id + layer * 11.0);
    // Never thinner than a couple of pixels, so the streaks do not turn into stair steps.
    float width = max(0.11, columns.x * 2.2 / u_res.y);
    float line = smoothstep(width, 0.0, abs(f.x - 0.25 - h * 0.5)) * 0.11 / width * 1.15;
    float tail = smoothstep(0.0, 0.5, f.y) * smoothstep(0.85, 0.5, f.y);
    total += step(1.0 - clamp(u_p0 * 0.2, 0.0, 0.7), h) * line * tail * (0.14 + layer * 0.07);
  }
  return total * u_p3;
}
float lookValue(vec2 uv) {
  float t = u_phase;
  float value;
  if (uv.y >= FLOOR_HORIZON) {
    value = 0.08 + exp(-(uv.y - FLOOR_HORIZON) * 7.0) * 0.18 + fbm(uv * 2.5 + vec2(t * 0.03, 0.0), 0.3) * 0.08;
    value += lamps(uv.x, uv.y, 1.0) * 0.6 * u_p4;
  } else {
    float depth = FLOOR_HORIZON - uv.y;
    float lens = depth + 0.13;
    vec2 floor_ = vec2(uv.x / lens, 1.0 / lens) * 2.6;
    // How much floor one pixel covers, across and into the distance. Anything finer than that has to be
    // widened or faded out, or it comes out jagged: there are no screen derivatives here to do it.
    float pixel = 1.0 / u_res.y;
    float across = 2.6 / lens * pixel, into = across / lens;
    float rings = 0.0, sparks = 0.0;
    vec2 base = floor(floor_);
    for (int y = -1; y <= 1; y++) {
      for (int x = -1; x <= 1; x++) {
        vec2 id = base + vec2(float(x), float(y));
        float start = hash21(id + 0.5);
        float cycle = t * (0.9 + hash21(id + 2.3) * 0.5) + start;
        float age = fract(cycle);
        vec2 turn = id + floor(cycle) * 7.31;
        if (hash21(turn + 5.0) > clamp(u_p0 * 0.55, 0.0, 1.0)) continue;
        vec2 centre = id + 0.2 + 0.6 * vec2(hash21(turn), hash21(turn + 13.7));
        vec2 from = floor_ - centre;
        float d = length(from);
        float reach = age * 0.75 * u_p1;
        float thick = 0.045 + age * 0.045;
        float fade = (1.0 - age) * (1.0 - age);
        // The size of a pixel measured across this ring. A thinner ring is drawn that wide, and fainter.
        vec2 side = from / max(d, 0.001);
        float blur = length(vec2(side.x * across, (side.x * uv.x / lens + side.y) * into));
        float width = max(thick, blur * 2.2);
        float strength = fade * thick / width;
        rings += smoothstep(width, 0.0, abs(d - reach)) * strength;
        rings += smoothstep(width, 0.0, abs(d - reach * 0.55)) * strength * 0.5;
        // The splash stands up from the floor, so it is drawn on the screen around the point of impact.
        float jump = age / 0.3;
        if (jump >= 1.0) continue;
        float away = 2.6 / centre.y - 0.13;
        if (away <= 0.0) continue;
        vec2 hit = vec2(centre.x * (away + 0.13) / 2.6, FLOOR_HORIZON - away);
        // A splash is only looked for in the cells around its point of impact, so far away it has to
        // stay small enough to fit in them; the farthest ones fade out instead of being cut.
        float near_ = away + 0.13;
        float scale = min(near_ * 0.16, near_ * near_ * 0.3);
        float shown = (1.0 - jump) * smoothstep(0.08, 0.24, away);
        float dot_ = scale * 0.18;
        float size = max(dot_, pixel * 2.8);
        for (int k = 0; k < 5; k++) {
          float n = float(k) - 2.0;
          float lift = 0.55 + hash21(turn + float(k)) * 0.65;
          vec2 drop = hit + vec2(n * 0.28 * jump, lift * 4.0 * jump * (1.0 - jump) * 0.55) * scale;
          sparks += (1.0 - smoothstep(0.0, size, length(uv - drop))) * shown * min(dot_ / size * 1.6, 1.0) * 1.15;
        }
        vec2 flash = (uv - hit) / max(scale * vec2(0.45, 0.2), vec2(pixel * 2.0));
        sparks += exp(-dot(flash, flash)) * shown * 0.55;
      }
    }
    float calm = smoothstep(0.0, 0.1, depth);
    rings *= calm;
    // The grain of the wet floor evens out where it would be smaller than the pixels.
    float wet = mix(fbm(floor_ * 0.55, 0.15), 0.47, smoothstep(0.012, 0.09, into));
    float fine = 1.0 - smoothstep(0.025, 0.13, into);
    float wobble = (noise(floor_ * 2.5 + vec2(0.0, t * 1.5)) - 0.5) * 0.05 * fine + rings * 0.018;
    float mirrored = FLOOR_HORIZON + depth * 0.75 + 0.02;
    float reflection = lamps(uv.x + wobble, mirrored, 3.2 + depth * 7.0) * (0.45 + wet * 0.8);
    value = 0.1 + wet * 0.24 + exp(-depth * 9.0) * 0.14 + reflection * 0.55 * u_p4;
    // Sparks add less where the floor is already bright, so they never burn into flat white shapes.
    value += rings * (0.3 + reflection * 0.6 + depth * 0.2);
    value += sparks * u_p2 * 0.75 * calm * (1.0 - clamp(value, 0.0, 1.0) * 0.5);
  }
  // Sky and floor melt into the same haze, so the horizon is not a hard line.
  float haze = 0.25 + lamps(uv.x, FLOOR_HORIZON + 0.03, 3.4) * 0.28 * u_p4;
  float gap = (uv.y - FLOOR_HORIZON) / 0.045;
  value = mix(value, haze, exp(-gap * gap));
  return clamp(value + fallingRain(uv, t), 0.0, 1.0);
}
`;

/** Ripples: a puddle seen from above, where every drop spreads rings that cross each other.
 *  p0 density, p1 size, p2 rings per drop, p3 reflection, p4 how fast the reflection drifts. */
const RIPPLES = `
float lookValue(vec2 uv) {
  float t = u_phase;
  float height = 0.0, flash = 0.0;
  for (int layer = 0; layer < 2; layer++) {
    float shift = float(layer) * 41.3;
    vec2 p = uv * (3.2 + float(layer) * 1.1) + shift;
    vec2 base = floor(p);
    for (int y = -1; y <= 1; y++) {
      for (int x = -1; x <= 1; x++) {
        vec2 id = base + vec2(float(x), float(y));
        float cycle = t * (0.55 + hash21(id + 2.3) * 0.35) + hash21(id + 0.5);
        float age = fract(cycle);
        vec2 turn = id + floor(cycle) * 7.31;
        if (hash21(turn + 5.0) > clamp(u_p0 * 0.5, 0.0, 1.0)) continue;
        vec2 centre = id + 0.2 + 0.6 * vec2(hash21(turn), hash21(turn + 13.7));
        float d = length(p - centre);
        float reach = age * 1.05 * u_p1;
        float behind = d - reach;
        // Rings trail inward from the front of the wave and die out as it spreads.
        float envelope = smoothstep(0.07, 0.0, behind) * smoothstep(-0.1 * u_p2, 0.0, behind);
        float fade = (1.0 - age) * (1.0 - age) * smoothstep(1.2, 0.7, d);
        height += sin(behind * 62.0) * envelope * fade;
        flash += exp(-d * d * 520.0) * smoothstep(0.09, 0.0, age);
      }
    }
  }
  vec2 view = uv * 1.5 + vec2(height * 0.09);
  float sky = fbm(view + vec2(t * 0.03, t * 0.015) * u_p4, 0.25);
  float value = 0.24 + smoothstep(0.25, 0.75, sky) * 0.42 * u_p3 + height * 0.42 + flash * 0.85;
  value += noise(uv * 90.0) * 0.025;
  return clamp(value, 0.0, 1.0);
}
`;

/** Microwave: view from inside a warm-lit microwave as food rotates on the glass turntable, with rising
 *  steam and the perforated door screen. p0 food (0 bowl, 1 pizza, 2 popcorn), p1 plate size, p2 steam,
 *  p3 interior light, p4 door mesh. Positive phase turns the turntable clockwise. */
const MICROWAVE = `
float mwBox(vec3 p, vec3 b) {
  vec3 q = abs(p) - b;
  return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0);
}
float mwCyl(vec3 p, float r, float h) {
  vec2 d = abs(vec2(length(p.xz), p.y)) - vec2(r, h);
  return min(max(d.x, d.y), 0.0) + length(max(d, 0.0));
}
float mwTorus(vec3 p, vec2 t) {
  vec2 q = vec2(length(p.xz) - t.x, p.y);
  return length(q) - t.y;
}
float mwSmin(float a, float b, float k) {
  float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}

// Returns vec2(distance, materialId): 1 = cavity, 2 = glass turntable, 3 = ceramic/crust, 4 = food/topping.
vec2 mwMap(vec3 p, float angle) {
  // Microwave cavity interior (inverted box).
  float cavity = -mwBox(p - vec3(0.0, 0.16, 0.1), vec3(1.32, 0.62, 1.25));
  vec2 res = vec2(cavity, 1.0);

  // Rotating local space on the turntable.
  float s = max(u_p1, 0.5);
  vec3 q = p - vec3(0.0, -0.37, -0.05);
  q.xz = rotation(angle) * q.xz;
  vec3 qs = q / s;

  // Glass turntable plate with raised rim.
  float plateBase = mwCyl(qs - vec3(0.0, 0.015, 0.0), 0.66, 0.018);
  float plateRim = mwTorus(qs - vec3(0.0, 0.032, 0.0), vec2(0.64, 0.022));
  float plate = mwSmin(plateBase, plateRim, 0.02) * s;
  if (plate < res.x) res = vec2(plate, 2.0);

  if (u_p0 < 0.5) {
    // 0: Steaming ceramic bowl of soup/ramen with floating garnish.
    float h = clamp((qs.y - 0.03) / 0.28, 0.0, 1.0);
    float outerR = mix(0.24, 0.42, sqrt(h));
    float bowlOuter = max(length(qs.xz) - outerR, max(0.03 - qs.y, qs.y - 0.31));
    float bowlInner = length(qs.xz) - (outerR - 0.035);
    float bowl = max(bowlOuter, -max(bowlInner, 0.09 - qs.y));
    float rim = mwTorus(qs - vec3(0.0, 0.31, 0.0), vec2(0.405, 0.02));
    bowl = mwSmin(bowl, rim, 0.015) * s;
    if (bowl < res.x) res = vec2(bowl, 3.0);

    // Soup surface + floating dumplings/chunks rotating inside.
    float ripple = sin(length(qs.xz) * 26.0 - u_clock * 2.2) * 0.004;
    float soup = max(length(qs.xz) - 0.365, abs(qs.y - (0.245 + ripple)) - 0.012);
    float chunk1 = length(qs - vec3(0.14, 0.255, 0.08)) - 0.055;
    float chunk2 = length(qs - vec3(-0.12, 0.25, -0.11)) - 0.05;
    float chunk3 = length(qs - vec3(0.03, 0.255, -0.15)) - 0.042;
    float chunk4 = length(qs - vec3(-0.16, 0.25, 0.12)) - 0.045;
    float food = min(soup, min(min(chunk1, chunk2), min(chunk3, chunk4))) * s;
    if (food < res.x) res = vec2(food, 4.0);
  } else if (u_p0 < 1.5) {
    // 1: Round pizza with puffy crust and pepperoni slices.
    float crust = mwTorus(qs - vec3(0.0, 0.075, 0.0), vec2(0.46, 0.048)) * s;
    float body = mwCyl(qs - vec3(0.0, 0.06, 0.0), 0.46, 0.026) * s;
    float pizzaBase = mwSmin(crust, body, 0.025);
    if (pizzaBase < res.x) res = vec2(pizzaBase, 3.0);

    // Pepperoni discs arranged around the pizza.
    float peps = 1e5;
    for (int i = 0; i < 6; i++) {
      float a = float(i) * 1.0472 + 0.3;
      vec2 c = vec2(cos(a), sin(a)) * 0.25;
      peps = min(peps, mwCyl(qs - vec3(c.x, 0.092, c.y), 0.072, 0.01));
    }
    peps = min(peps, mwCyl(qs - vec3(0.02, 0.093, -0.01), 0.075, 0.01)) * s;
    if (peps < res.x) res = vec2(peps, 4.0);
  } else {
    // 2: Puffed popcorn bowl with bumpy kernels mounded on top.
    float cup = mwCyl(qs - vec3(0.0, 0.14, 0.0), mix(0.22, 0.34, clamp(qs.y / 0.26, 0.0, 1.0)), 0.11) * s;
    if (cup < res.x) res = vec2(cup, 3.0);

    float mound = 1e5;
    for (int i = 0; i < 7; i++) {
      float fi = float(i);
      float a = fi * 2.39996;
      float r = i == 0 ? 0.0 : 0.12 + 0.09 * fract(fi * 0.37);
      float y = i == 0 ? 0.34 : 0.25 + 0.07 * fract(fi * 0.61);
      float pop = 0.012 * pow(max(0.0, sin(u_clock * 3.5 + fi * 4.1)), 14.0);
      vec3 c = vec3(cos(a) * r, y + pop, sin(a) * r);
      float k = length(qs - c) - (0.088 + 0.018 * sin(qs.x * 22.0 + fi) * cos(qs.z * 22.0));
      mound = mwSmin(mound, k, 0.03);
    }
    mound *= s;
    if (mound < res.x) res = vec2(mound, 4.0);
  }
  return res;
}

vec3 mwNormal(vec3 p, float angle) {
  vec2 e = vec2(0.0025, 0.0);
  return normalize(vec3(
    mwMap(p + e.xyy, angle).x - mwMap(p - e.xyy, angle).x,
    mwMap(p + e.yxy, angle).x - mwMap(p - e.yxy, angle).x,
    mwMap(p + e.yyx, angle).x - mwMap(p - e.yyx, angle).x
  ));
}

float lookValue(vec2 uv) {
  float angle = -u_phase * 1.15;
  vec3 ro = vec3(0.0, 0.28, 1.32);
  vec3 target = vec3(0.0, -0.14, -0.05);
  vec3 fwd = normalize(target - ro);
  vec3 right = normalize(cross(fwd, vec3(0.0, 1.0, 0.0)));
  vec3 up = cross(right, fwd);
  vec3 rd = normalize(fwd * 1.45 + right * uv.x + up * uv.y);

  float t = 0.0;
  float mat = 1.0;
  for (int i = 0; i < 48; i++) {
    vec2 h = mwMap(ro + rd * t, angle);
    mat = h.y;
    if (h.x < 0.002 || t > 3.6) break;
    t += h.x * 0.88;
  }

  vec3 p = ro + rd * t;
  vec3 n = mwNormal(p, angle);
  vec3 lightPos = vec3(0.82, 0.62, 0.25);
  vec3 toLight = lightPos - p;
  float lightDist = length(toLight);
  vec3 ldir = toLight / max(lightDist, 0.001);
  float flicker = 1.0 + 0.012 * sin(u_clock * 31.0) + 0.008 * sin(u_clock * 13.7);
  float atten = u_p3 * flicker / (0.65 + lightDist * lightDist * 0.55);

  // Soft shadow toward the interior lamp.
  float sh = 1.0;
  float st = 0.03;
  for (int i = 0; i < 14; i++) {
    float d = mwMap(p + ldir * st, angle).x;
    sh = min(sh, clamp(6.0 * d / st, 0.0, 1.0));
    st += clamp(d, 0.03, 0.18);
    if (sh < 0.05 || st > lightDist) break;
  }

  float diff = max(dot(n, ldir), 0.0) * (0.35 + 0.65 * sh);
  vec3 hvec = normalize(ldir - rd);
  float spec = pow(max(dot(n, hvec), 0.0), mat == 2.0 ? 48.0 : mat == 3.0 ? 28.0 : 14.0);
  float rim = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);

  float value = 0.0;
  if (mat < 1.5) {
    // Cavity interior walls with soft brushed grain and side vent slots.
    float wallShade = 0.10 + diff * 0.44 * atten + spec * 0.14 * atten;
    // Contact shadow under the turntable on the cavity floor.
    float floorShadow = 1.0 - 0.55 * smoothstep(-0.35, -0.46, p.y) * smoothstep(0.76 * u_p1, 0.25 * u_p1, length(p.xz - vec2(0.0, -0.05)));
    wallShade *= floorShadow;
    // Ventilation slots on the right wall.
    if (p.x > 1.24 && abs(p.z + 0.2) < 0.34 && abs(p.y - 0.18) < 0.22) {
      float slot = smoothstep(0.018, 0.008, abs(fract(p.y * 16.0) - 0.5));
      wallShade *= mix(1.0, 0.35, slot);
    }
    // Glowing interior lamp housing on the upper right.
    float lampGlow = exp(-length(p - lightPos) * 2.8) * 0.72 * u_p3 * flicker;
    value = wallShade + lampGlow;
  } else if (mat < 2.5) {
    // Glass turntable with subtle radial ribs that visibly rotate.
    vec2 rp = rotation(angle) * (p.xz - vec2(0.0, -0.05));
    float ribs = 0.5 + 0.5 * sin(atan(rp.y, rp.x) * 18.0);
    float ring = smoothstep(0.04, 0.0, abs(length(rp) - 0.52 * u_p1));
    value = 0.22 + diff * 0.42 * atten + spec * 0.75 * atten + rim * 0.26 + ribs * 0.06 + ring * 0.12;
  } else if (mat < 3.5) {
    // Ceramic bowl / pizza crust / popcorn cup.
    vec2 rp = rotation(angle) * (p.xz - vec2(0.0, -0.05));
    float grain = fbm(rp * 8.0, 0.4) * 0.10;
    float stripes = u_p0 >= 1.5 ? smoothstep(0.45, 0.55, sin(atan(rp.y, rp.x) * 10.0)) * 0.14 : 0.0;
    value = 0.26 + diff * 0.54 * atten + spec * 0.48 * atten + rim * 0.18 + grain + stripes;
  } else {
    // Food surface / toppings with organic heat texture.
    vec2 rp = rotation(angle) * (p.xz - vec2(0.0, -0.05));
    float tex = fbm(rp * 11.0 + vec2(0.0, u_clock * 0.08), 0.7);
    value = 0.22 + diff * 0.62 * atten + spec * 0.32 * atten + tex * 0.22 + rim * 0.14;
  }

  // Rising hot steam curling above the food.
  if (u_p2 > 0.001) {
    vec2 sp = vec2(uv.x * 3.4, uv.y * 2.4 - u_clock * 0.42);
    float wisp = fbm(sp + vec2(fbm(sp * 1.3 + 2.1, 0.5) * 0.7, 0.0), 0.6);
    float plume = smoothstep(0.48, 0.82, wisp);
    float mask = exp(-uv.x * uv.x * 7.5) * smoothstep(-0.18, 0.08, uv.y) * smoothstep(0.55, 0.12, uv.y);
    value += plume * mask * 0.34 * u_p2 * (0.45 + 0.55 * clamp(u_p3, 0.2, 1.5));
  }

  // Subtle curved glass reflection across the microwave door.
  float glassSheen = smoothstep(0.16, 0.0, abs(uv.x - uv.y * 0.75 + 0.35)) * 0.06;
  value += glassSheen;

  // Classic perforated microwave door mesh overlay.
  if (u_p4 > 0.001) {
    float cells = 64.0;
    vec2 g = uv * cells;
    g.x += mod(floor(g.y), 2.0) * 0.5;
    vec2 f = fract(g) - 0.5;
    float hole = smoothstep(0.36, 0.22, length(f));
    float meshMask = mix(0.48, 1.0, hole);
    value *= mix(1.0, meshMask, clamp(u_p4 * 0.55, 0.0, 0.85));
  }

  return clamp(value, 0.0, 1.0);
}
`;

const POST = `
vec3 aces(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }
float bayer2(float x, float y) { return 2.0 * x + 3.0 * y - 4.0 * x * y; }
// 4x4 Bayer threshold: the 2x2 pattern repeated at two scales.
float bayer4(vec2 p) {
  vec2 q = mod(floor(p), 4.0), lo = mod(q, 2.0), hi = floor(q / 2.0);
  return (4.0 * bayer2(lo.x, lo.y) + bayer2(hi.x, hi.y) + 0.5) / 16.0;
}

void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * u_res) / u_res.y;
  float value = lookValue(uv);
  value = pow(value, exp2(-u_bias * 2.0));
  value = clamp((value - 0.5) * (1.0 + u_sharp * 5.0) + 0.5, 0.0, 1.0);
  vec3 color = texture2D(u_lut, vec2(value, 0.5)).rgb;

  // Grade, in display space.
  color *= u_bright;
  color = (color - 0.5) * u_gcontrast + 0.5;
  float luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
  color = mix(vec3(luma), color, u_sat);
  color = max(color, 0.0);

  // Tone, in linear light.
  vec3 lin = pow(color, vec3(2.2)) * exp2(u_exposure);
  lin = u_aces > 0.5 ? aces(lin) : clamp(lin, 0.0, 1.0);
  color = pow(lin, vec3(1.0 / 2.2));

  float r = length(uv * vec2(1.0, 1.15));
  color *= 1.0 - u_vignette * smoothstep(0.25, 1.1, r);

  // Grain, in grain-sized cells. Mid-tone focus keeps it out of pure blacks and whites.
  if (u_grainAmount > 0.0) {
    vec2 cell = floor(gl_FragCoord.xy / max(u_grainSize * u_dpr, 0.5));
    float frame = u_grainAnimate > 0.5 ? floor(u_clock * 24.0) : 0.0;
    vec2 s = cell + vec2(u_seed * 37.0, frame * 11.0);
    float n1 = hash21(s) - 0.5, n2 = hash21(s + 19.7) - 0.5, n3 = hash21(s + 41.3) - 0.5;
    float n = u_grainType > 0.5 ? (n1 + n2 + n3) * 0.66 : n1 * 2.0;
    float l = dot(color, vec3(0.2126, 0.7152, 0.0722));
    float weight = mix(1.0, 4.0 * l * (1.0 - l), u_grainMid);
    vec3 grain = mix(vec3(n), vec3(n1, n2, n3) * 2.0, u_grainColor);
    color += grain * u_grainAmount * 4.0 * weight;
  }

  // Ordered dither: a handful of levels per channel, spread with a Bayer pattern.
  if (u_dither > 0.5) {
    float levels = 7.0;
    color = floor(color * levels + bayer4(gl_FragCoord.xy / max(u_dpr, 1.0))) / levels;
  }
  gl_FragColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
`;

const BODIES: Record<string, string> = {
  nebula: NEBULA, space: SPACE, galaxy: GALAXY, ocean: OCEAN, sunset: SUNSET, blackhole: BLACKHOLE,
  blizzard: BLIZZARD, rain: RAIN, ripples: RIPPLES, microwave: MICROWAVE,
};

/** The whole fragment shader of a look (an unknown id gives Nebula). */
export const fragmentShader = (look: string) => COMMON + (BODIES[look] ?? NEBULA) + POST;
export const SHADER_LOOKS = Object.keys(BODIES);
