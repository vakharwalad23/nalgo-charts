package io.github.vakharwalad23.nalgocharts;

import com.facebook.react.BaseReactPackage;
import com.facebook.react.bridge.NativeModule;
import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.module.model.ReactModuleInfo;
import com.facebook.react.module.model.ReactModuleInfoProvider;
import java.util.Map;

/** The package React Native links by itself. */
public class NalgoChartsPackage extends BaseReactPackage {
  @Override
  public NativeModule getModule(String name, ReactApplicationContext context) {
    return name.equals(NalgoChartsModule.NAME) ? new NalgoChartsModule(context) : null;
  }

  @Override
  public ReactModuleInfoProvider getReactModuleInfoProvider() {
    String name = NalgoChartsModule.NAME;
    return () ->
        Map.of(
            name,
            new ReactModuleInfo(name, NalgoChartsModule.class.getName(), false, false, false, true));
  }
}
