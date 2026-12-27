import { processColor } from 'react-native'

/**
 * A color as `0xrrggbbaa`, read by React Native itself.
 * @throws RangeError when it is no color
 */
export const colorWord = (color: string): number => {
  const word = processColor(color)
  if (typeof word !== 'number') throw new RangeError(`unknown color: ${color}`)
  // React Native puts the opacity first
  return ((word << 8) | (word >>> 24)) >>> 0
}
