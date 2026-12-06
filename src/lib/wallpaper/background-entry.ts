/** Entry of the bundle the new tab page loads (`public/new-tab/nebula-background.js`): the same engine and
 *  looks as the editor, behind a small global API, because the new tab page is plain scripts with no build step.
 *  Rebuild with `npm run build:nebula`. */
import { createRenderer, type Renderer } from "./renderer";
import { lutFromParams, lutToCss } from "./gradient";
import { LOOKS, lookById } from "./looks";
import { defaultPalette, defaultParams, sanitizeParams } from "./params";

export interface NebulaBackground { update(settings: unknown, look?: string): void; destroy(): void }

function start(canvas: HTMLCanvasElement, report: (error: unknown) => void): NebulaBackground | null {
  const renderer = createRenderer(canvas, report);
  if (!renderer) return null;
  return {
    update(settings, look) {
      const params = sanitizeParams(settings);
      renderer.update(params, lutFromParams(params), lookById(look).id);
    },
    destroy() { renderer.destroy(); },
  };
}

/** Seconds into the movement the still pictures are taken at, so a moving look shows its shapes. */
const PREVIEW_SECONDS = 8;
let previewRenderer: Renderer | null = null;
let previewCanvas: HTMLCanvasElement | null = null;

/** Draws a still picture of some settings into `target` (a 2D canvas, drawn at its own size). One hidden WebGL
 *  canvas serves every picture, so a long list of presets never opens a context each. False when it could not
 *  be drawn; the caller keeps its own fallback then. */
function preview(target: HTMLCanvasElement, settings: unknown, look: string | undefined, report: (error: unknown) => void): boolean {
  const context = target.getContext("2d");
  if (!context) return false;
  if (!previewRenderer) {
    previewCanvas = document.createElement("canvas");
    previewRenderer = createRenderer(previewCanvas, report);
    if (!previewRenderer) { previewCanvas = null; return false; }
  }
  const params = sanitizeParams(settings);
  if (!previewRenderer.stillFrame(params, lutFromParams(params), lookById(look).id, target.width, target.height, PREVIEW_SECONDS)) {
    // A lost context is not coming back for this canvas: start a new one next time.
    previewRenderer.destroy();
    previewRenderer = null;
    previewCanvas = null;
    return false;
  }
  // Copied while the frame is still in the WebGL canvas, before the page returns to the event loop.
  context.drawImage(previewCanvas!, 0, 0, target.width, target.height);
  return true;
}

const api = {
  start,
  sanitize: sanitizeParams,
  /** The animated looks that can be chosen, with their names. */
  looks: () => LOOKS.map(({ id, name }) => ({ id, name })),
  /** The settings a look starts with in the editor. */
  lookParams: (look: string) => ({ ...defaultParams(), ...defaultPalette(lookById(look).id) }),
  /** A small CSS gradient that shows the colors of some settings. */
  gradientCss: (settings: unknown) => lutToCss(lutFromParams(sanitizeParams(settings)), 8),
  preview,
};
(window as unknown as { __sparkNebula: typeof api }).__sparkNebula = api;
