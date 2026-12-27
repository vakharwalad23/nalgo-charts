import { TurboModuleRegistry, type TurboModule } from 'react-native'

export interface Spec extends TurboModule {
  /** The version of the interface to the engine. */
  abi(): number
}

// Asking for the module is what puts the engine in this runtime
export default TurboModuleRegistry.get<Spec>('NalgoCharts')
