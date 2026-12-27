#import "NalgoCharts.h"

#import "chart.h"

@implementation NalgoCharts

RCT_EXPORT_MODULE()

- (void)installJSIBindingsWithRuntime:(facebook::jsi::Runtime &)runtime
                          callInvoker:
                              (const std::shared_ptr<facebook::react::CallInvoker> &)callInvoker {
  nalgocharts::install(runtime);
}

- (NSNumber *)abi {
  return @(nalgo_chart_abi());
}

- (std::shared_ptr<facebook::react::TurboModule>)getTurboModule:
    (const facebook::react::ObjCTurboModule::InitParams &)params {
  return std::make_shared<facebook::react::NativeNalgoChartsSpecJSI>(params);
}

@end
