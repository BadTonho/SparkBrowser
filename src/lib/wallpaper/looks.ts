/** The looks of the background editor and the controls of each one. Pure data (the drawing code is in
 *  `shaders.ts`), so it can be tested in node and used by the editor and by the new tab page.
 *
 *  Every control has a number as its value (a choice stores the number of the option, a toggle 0 or 1), so
 *  presets keep a single format. The `speed` and `direction` controls of a look are used by the renderer to
 *  advance the look's time; all the other controls reach its shader, in order, as `u_p0`, `u_p1`, ... */
import type { Blend } from "./color";
import type { Spec } from "./params";

export type ControlGroup = "shape" | "motion";
interface Text { en: string; pt: string }
/** The colors and gradient a look starts with: eight `#rrggbb` colors, of which `activeColors` are used. */
export interface LookPalette { colors: string[]; activeColors: number; blend: Blend; bias: number; sharpness: number }
interface Base { key: string; label: Text; group: ControlGroup; default: number }
export interface SliderControl extends Base { type: "slider"; spec: Spec }
export interface ChoiceControl extends Base { type: "choice"; options: { value: number; label: Text }[] }
export interface ToggleControl extends Base { type: "toggle" }
export type Control = SliderControl | ChoiceControl | ToggleControl;
export interface LookDef {
  id: string;
  name: Text;
  palette: LookPalette;
  /** Key of the slider that sets how fast the look moves. */
  speed: string;
  /** Key of the choice (1 or −1) that sets which way it moves. */
  direction?: string;
  controls: Control[];
}

export const MAX_SHADER_CONTROLS = 8;
export const DEFAULT_LOOK = "nebula";

const slider = (group: ControlGroup, key: string, en: string, pt: string, min: number, max: number, step: number, decimals: number, value: number): SliderControl =>
  ({ type: "slider", key, label: { en, pt }, group, spec: { min, max, step, decimals }, default: value });
const direction = (forward: Text, backward: Text): ChoiceControl => ({
  type: "choice", key: "direction", group: "motion", label: { en: "Direction", pt: "Direção" }, default: 1,
  options: [{ value: 1, label: forward }, { value: -1, label: backward }],
});

const palette = (colors: string[], bias = 0, sharpness = 0): LookPalette => ({ colors, activeColors: 6, blend: "oklab", bias, sharpness });
/** The warm palette Nebula and Space start with. */
const EMBER = palette(["#05050c", "#120f2e", "#ff9a3d", "#ffc566", "#ff6b61", "#ffe6c2", "#2a1a0c", "#3a2412"], 0.22, 0.18);
const same = (en: string): Text => ({ en, pt: en });

export const LOOKS: LookDef[] = [
  {
    id: "nebula", name: same("Nebula"), palette: EMBER, speed: "drift", direction: "direction",
    controls: [
      slider("shape", "scale", "Scale", "Escala", 0.5, 8, 0.01, 2, 3),
      slider("shape", "billow", "Billow", "Ondulação", 0, 3, 0.01, 2, 1.42),
      slider("shape", "contrast", "Contrast", "Contraste", 0.2, 3, 0.01, 2, 1.35),
      slider("shape", "stars", "Stars", "Estrelas", 0, 4, 0.01, 2, 1.8),
      slider("motion", "drift", "Speed", "Velocidade", 0, 2, 0.005, 3, 0.29),
      direction({ en: "Forward", pt: "Para frente" }, { en: "Backward", pt: "Para trás" }),
      slider("motion", "angle", "Angle", "Ângulo", 0, 360, 1, 0, 0),
    ],
  },
  {
    id: "space", name: same("Space"), palette: EMBER, speed: "speed", direction: "direction",
    controls: [
      slider("shape", "density", "Density", "Densidade", 0.2, 3, 0.01, 2, 1),
      slider("shape", "size", "Size", "Tamanho", 0.3, 3, 0.01, 2, 1),
      slider("shape", "twinkle", "Twinkle", "Cintilação", 0, 1, 0.01, 2, 0.5),
      slider("shape", "depth", "Depth", "Profundidade", 0, 2, 0.01, 2, 1),
      slider("shape", "glow", "Glow", "Brilho de fundo", 0, 2, 0.01, 2, 0.8),
      slider("motion", "speed", "Speed", "Velocidade", 0, 2, 0.005, 3, 0.29),
      direction({ en: "Toward you", pt: "Na sua direção" }, { en: "Away from you", pt: "Para longe" }),
      slider("motion", "sway", "Sway", "Balanço", 0, 2, 0.01, 2, 0),
    ],
  },
  {
    id: "galaxy", name: same("Galaxy"), palette: palette(["#010106", "#0b0d21", "#293259", "#6d7cab", "#d9bcb2", "#fff5e3", "#15102a", "#3a2a52"]), speed: "speed", direction: "direction",
    controls: [
      slider("shape", "arms", "Arms", "Braços", 1, 6, 1, 0, 2),
      slider("shape", "twist", "Twist", "Torção", 0, 8, 0.01, 2, 3.5),
      slider("shape", "core", "Core", "Núcleo", 0, 2, 0.01, 2, 1),
      slider("shape", "dust", "Dust", "Poeira", 0, 2, 0.01, 2, 1),
      slider("shape", "stars", "Stars", "Estrelas", 0, 3, 0.01, 2, 1),
      slider("shape", "tilt", "Tilt", "Inclinação", 0, 1, 0.01, 2, 0.45),
      slider("motion", "speed", "Rotation speed", "Velocidade de rotação", 0, 2, 0.005, 3, 0.5),
      direction({ en: "Clockwise", pt: "Horário" }, { en: "Counterclockwise", pt: "Anti-horário" }),
      slider("motion", "breathing", "Breathing", "Respiração", 0, 1, 0.01, 2, 0),
    ],
  },
  {
    id: "ocean", name: { en: "Ocean", pt: "Mar" }, speed: "speed", direction: "direction",
    palette: palette(["#02111f", "#043654", "#06647e", "#0a97a4", "#58cfc6", "#ecfffb", "#0b2033", "#103248"]),
    controls: [
      slider("shape", "scale", "Scale", "Escala", 0.4, 3, 0.01, 2, 1),
      slider("shape", "swell", "Swell", "Ondulação", 0, 2, 0.01, 2, 1),
      slider("shape", "caustics", "Light reflections", "Reflexos de luz", 0, 2, 0.01, 2, 1),
      slider("shape", "foam", "Foam", "Espuma", 0, 2, 0.01, 2, 0.55),
      slider("motion", "speed", "Speed", "Velocidade", 0, 2, 0.005, 3, 0.35),
      direction({ en: "Forward", pt: "Para frente" }, { en: "Backward", pt: "Para trás" }),
      slider("motion", "angle", "Angle", "Ângulo", 0, 360, 1, 0, 20),
    ],
  },
  {
    id: "sunset", name: { en: "Sunset", pt: "Pôr do sol" }, speed: "speed", direction: "direction",
    palette: palette(["#0d0b24", "#2c1b4f", "#7c2a5e", "#d9503f", "#ff9d45", "#fff0c2", "#1a1236", "#3a2058"]),
    controls: [
      slider("shape", "sunSize", "Sun size", "Tamanho do sol", 0.3, 2.5, 0.01, 2, 1),
      slider("shape", "sunHeight", "Sun height", "Altura do sol", -0.1, 0.4, 0.005, 3, 0.09),
      slider("shape", "waves", "Waves", "Ondas", 0, 2, 0.01, 2, 1),
      slider("shape", "reflection", "Reflection", "Reflexo", 0, 2, 0.01, 2, 1),
      slider("shape", "clouds", "Clouds", "Nuvens", 0, 2, 0.01, 2, 1),
      slider("shape", "horizon", "Horizon", "Horizonte", -0.25, 0.25, 0.005, 3, 0),
      slider("motion", "speed", "Speed", "Velocidade", 0, 2, 0.005, 3, 0.3),
      direction({ en: "Toward you", pt: "Na sua direção" }, { en: "Away from you", pt: "Para longe" }),
    ],
  },
  {
    id: "blackhole", name: { en: "Black hole", pt: "Buraco negro" }, speed: "speed", direction: "direction",
    palette: palette(["#000002", "#1c0604", "#6e1a05", "#df570c", "#ffb347", "#fff3da", "#10040a", "#3a0c06"]),
    controls: [
      slider("shape", "size", "Size", "Tamanho", 0.4, 2.2, 0.01, 2, 1.1),
      slider("shape", "disk", "Disk", "Disco", 0, 2, 0.01, 2, 1),
      slider("shape", "tilt", "Tilt", "Inclinação", 0, 1, 0.01, 2, 0.82),
      slider("shape", "lensing", "Lensing", "Lente gravitacional", 0, 2, 0.01, 2, 1),
      slider("shape", "glow", "Glow", "Brilho", 0, 2, 0.01, 2, 1),
      slider("shape", "stars", "Stars", "Estrelas", 0, 3, 0.01, 2, 1),
      slider("motion", "speed", "Rotation speed", "Velocidade de rotação", 0, 2, 0.005, 3, 0.4),
      direction({ en: "Clockwise", pt: "Horário" }, { en: "Counterclockwise", pt: "Anti-horário" }),
    ],
  },
  {
    id: "blizzard", name: { en: "Blizzard", pt: "Nevasca" }, speed: "speed",
    palette: palette(["#0b1220", "#1c2b44", "#3e5575", "#7b95b3", "#c2d4e7", "#ffffff", "#101a2c", "#2a3c58"]),
    controls: [
      slider("shape", "density", "Density", "Densidade", 0.2, 3, 0.01, 2, 1.4),
      slider("shape", "size", "Flake size", "Tamanho dos flocos", 0.3, 2.5, 0.01, 2, 1),
      slider("motion", "speed", "Speed", "Velocidade", 0, 2, 0.005, 3, 0.6),
      slider("motion", "wind", "Wind", "Vento", -2, 2, 0.01, 2, 0.9),
      slider("motion", "gusts", "Gusts", "Rajadas", 0, 2, 0.01, 2, 1),
      slider("shape", "fog", "Fog", "Névoa", 0, 2, 0.01, 2, 1),
    ],
  },
  {
    id: "rain", name: { en: "Rain", pt: "Chuva" }, speed: "speed",
    palette: palette(["#04060c", "#0e1a2c", "#1f3a57", "#3d6a8b", "#8fbbd2", "#eef8ff", "#0a1220", "#162a40"]),
    controls: [
      slider("shape", "density", "Density", "Densidade", 0.2, 2, 0.01, 2, 1.3),
      slider("shape", "rings", "Ring size", "Tamanho dos anéis", 0.3, 1.6, 0.01, 2, 1),
      slider("shape", "splash", "Splashes", "Respingos", 0, 2, 0.01, 2, 1),
      slider("shape", "streaks", "Falling rain", "Chuva caindo", 0, 2, 0.01, 2, 1),
      slider("shape", "reflections", "Reflections", "Reflexos", 0, 2, 0.01, 2, 1),
      slider("motion", "speed", "Speed", "Velocidade", 0, 2, 0.005, 3, 0.55),
      slider("motion", "wind", "Wind", "Vento", -2, 2, 0.01, 2, 0.4),
    ],
  },
  {
    id: "ripples", name: { en: "Ripples", pt: "Gotas" }, speed: "speed",
    palette: palette(["#05100f", "#0c2325", "#163f40", "#2e6a69", "#8ac3bc", "#f0fffb", "#091a1a", "#102f30"]),
    controls: [
      slider("shape", "density", "Density", "Densidade", 0.2, 2, 0.01, 2, 1),
      slider("shape", "size", "Ring size", "Tamanho dos anéis", 0.3, 1.1, 0.01, 2, 0.9),
      slider("shape", "count", "Rings per drop", "Anéis por gota", 1, 5, 0.1, 1, 3),
      slider("shape", "reflection", "Reflection", "Reflexo", 0, 2, 0.01, 2, 1),
      slider("motion", "speed", "Speed", "Velocidade", 0, 2, 0.005, 3, 0.45),
      slider("motion", "drift", "Reflection drift", "Deriva do reflexo", 0, 3, 0.01, 2, 1),
    ],
  },
  {
    id: "microwave", name: { en: "Microwave", pt: "Micro-ondas" }, speed: "speed", direction: "direction",
    palette: palette(["#0a0603", "#24160a", "#6b3c10", "#c97b22", "#f5c56b", "#fff6dc", "#1a0e06", "#3d220a"], 0.08, 0.12),
    controls: [
      {
        type: "choice", key: "food", group: "shape", label: { en: "Food", pt: "Comida" }, default: 0,
        options: [
          { value: 0, label: { en: "Bowl", pt: "Tigela" } },
          { value: 1, label: { en: "Pizza", pt: "Pizza" } },
          { value: 2, label: { en: "Popcorn", pt: "Pipoca" } },
        ],
      },
      slider("shape", "size", "Plate size", "Tamanho do prato", 0.65, 1.45, 0.01, 2, 1),
      slider("shape", "steam", "Steam", "Vapor", 0, 2, 0.01, 2, 1),
      slider("shape", "lamp", "Interior light", "Luz interna", 0.3, 2, 0.01, 2, 1.1),
      slider("shape", "mesh", "Door mesh", "Grade da porta", 0, 1.5, 0.01, 2, 0.7),
      slider("motion", "speed", "Rotation speed", "Velocidade de rotação", 0, 2, 0.005, 3, 0.45),
      direction({ en: "Clockwise", pt: "Horário" }, { en: "Counterclockwise", pt: "Anti-horário" }),
    ],
  },
];

export const lookById = (id: unknown): LookDef => LOOKS.find(look => look.id === id) ?? LOOKS[0];
export const isLook = (id: unknown): id is string => LOOKS.some(look => look.id === id);
/** The controls the shader receives (all but speed and direction), in the order of `u_p0`, `u_p1`, ... */
export const shaderControls = (look: LookDef): Control[] => look.controls.filter(item => item.key !== look.speed && item.key !== look.direction);
