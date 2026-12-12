/** Map a click through the centered object-fit: contain image, excluding letterbox margins.
 * @param {{left:number,top:number,width:number,height:number}} rect
 * @param {{width:number,height:number}} frame
 * @param {number} clientX
 * @param {number} clientY
 */
export function lumenPoint(rect, frame, clientX, clientY) {
  const scale = Math.min(rect.width / frame.width, rect.height / frame.height);
  if (!Number.isFinite(scale) || scale <= 0) return null;
  const x = (clientX - rect.left - (rect.width - frame.width * scale) / 2) / scale;
  const y = (clientY - rect.top - (rect.height - frame.height * scale) / 2) / scale;
  return x >= 0 && x < frame.width && y >= 0 && y < frame.height ? { x, y } : null;
}
