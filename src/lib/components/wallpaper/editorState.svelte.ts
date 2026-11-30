import { lutFromParams } from "../../wallpaper/gradient";
import { defaultParams, resetEffects, resetGradient, switchLook, type EditorParams, type Palette } from "../../wallpaper/params";

/** What the editor is showing: the chosen look and its settings. Kept in memory only for now. */
class EditorState {
  look = $state("nebula");
  params = $state<EditorParams>(defaultParams());
  /** The palette each look was left with. */
  private palettes: Record<string, Palette> = {};
  /** The gradient as a 256 x 1 strip, rebuilt whenever the colors, stops or blend change. */
  lut = $derived.by(() => lutFromParams(this.params));
  /** Shows another look, with the colors and gradient it was left with. */
  chooseLook(id: string) {
    if (id === this.look) return;
    const next = switchLook(this.params, this.palettes, this.look, id);
    this.palettes = next.palettes;
    this.params = next.params;
    this.look = id;
  }
  resetGradient() { this.params = resetGradient(this.params, this.look); }
  resetEffects() { this.params = resetEffects(this.params); }
}

export const editor = new EditorState();
