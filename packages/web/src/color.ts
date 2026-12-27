let probe: CanvasRenderingContext2D | null = null

/**
 * A CSS color as `0xrrggbbaa`, read by the browser itself.
 * @throws RangeError when it is no color
 */
export const colorWord = (color: string): number => {
  const hex = /^#([\da-f]{6})([\da-f]{2})?$/i.exec(color)
  if (hex) return parseInt((hex[1] ?? '') + (hex[2] ?? 'ff'), 16)
  probe ??= document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  if (!probe || !CSS.supports('color', color)) throw new RangeError(`unknown color: ${color}`)
  probe.canvas.width = 1
  probe.fillStyle = color
  probe.fillRect(0, 0, 1, 1)
  const [r = 0, g = 0, b = 0, a = 0] = probe.getImageData(0, 0, 1, 1).data
  return ((r << 24) | (g << 16) | (b << 8) | a) >>> 0
}
