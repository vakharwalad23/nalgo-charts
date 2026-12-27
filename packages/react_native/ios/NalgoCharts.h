#pragma once

#import <NalgoChartsSpec/NalgoChartsSpec.h>
#import <ReactCommon/RCTTurboModuleWithJSIBindings.h>

/// Puts the engine in the JavaScript runtime.
@interface NalgoCharts : NSObject <NativeNalgoChartsSpec, RCTTurboModuleWithJSIBindings>
@end
