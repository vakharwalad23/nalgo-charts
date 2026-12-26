// Loads the app of the framework named in the address
import { walk } from './walk.js'

window.walk = walk
await import(`../build/apps/${new URL(location.href).searchParams.get('in')}.js`)
