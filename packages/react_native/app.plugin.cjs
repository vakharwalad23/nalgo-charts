// The config plugin for Expo. Android phones of today are ARM and emulators are ARM or 64-bit x86, and
// the engine is built for those. An app that also held 32-bit x86 would start there without an engine.

const ABIS = ['arm64-v8a', 'armeabi-v7a', 'x86_64']
const KEY = 'reactNativeArchitectures'

const withAbis = (properties) => {
  const known = properties.find(({ type, key }) => type === 'property' && key === KEY)
  const kept = known?.value.split(',').filter((abi) => ABIS.includes(abi)) ?? []
  const value = (kept.length > 0 ? kept : ABIS).join(',')
  return [...properties.filter((one) => one !== known), { type: 'property', key: KEY, value }]
}

module.exports = (config) => {
  const { withGradleProperties } = require('expo/config-plugins')
  return withGradleProperties(config, (gradle) => {
    gradle.modResults = withAbis(gradle.modResults)
    return gradle
  })
}
module.exports.withAbis = withAbis
