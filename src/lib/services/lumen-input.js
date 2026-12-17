/** Keys Lumen handles. Escape is left out: it returns to the default engine. */
const KEYS = new Set([
  "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown",
  "Home", "End", "Backspace", "Delete", "Tab", "Enter", " ",
]);

/**
 * Turns a key press into Lumen input, or null when something else handles it: characters arrive as
 * text (see `lumenTextActions`), and shortcuts such as Ctrl+Tab and Alt+arrows stay with the browser.
 * @param {{key:string,ctrlKey:boolean,altKey:boolean,metaKey:boolean,shiftKey:boolean,isComposing?:boolean}} event
 * @returns {{kind:"key",key:string,shift:boolean,control:boolean}|null}
 */
export function lumenKeyAction(event) {
  if (event.isComposing || event.metaKey || event.altKey || !KEYS.has(event.key)) return null;
  if (event.ctrlKey && event.key === "Tab") return null;
  return { kind: "key", key: event.key, shift: event.shiftKey, control: event.ctrlKey };
}

/**
 * Splits typed or pasted text into the pieces one Lumen command accepts.
 * @param {string} text
 * @returns {{kind:"text",text:string}[]}
 */
export function lumenTextActions(text) {
  const characters = [...text];
  const actions = [];
  for (let i = 0; i < characters.length; i += 64) {
    actions.push({ kind: /** @type {const} */ ("text"), text: characters.slice(i, i + 64).join("") });
  }
  return actions;
}

/**
 * Splits the binary reply `[u32 LE metadata length][metadata JSON][RGBA8 pixels]`.
 * `pixels` is null when the page did not change.
 * @param {ArrayBuffer} reply
 */
export function decodeLumenFrame(reply) {
  const length = new DataView(reply).getUint32(0, true);
  const info = JSON.parse(new TextDecoder().decode(new Uint8Array(reply, 4, length)));
  const pixels = new Uint8ClampedArray(reply, 4 + length);
  if (pixels.length !== 0 && pixels.length !== info.width * info.height * 4) {
    throw new Error("lumen.frame_failed: unexpected pixel count");
  }
  return { ...info, pixels: pixels.length ? pixels : null };
}
