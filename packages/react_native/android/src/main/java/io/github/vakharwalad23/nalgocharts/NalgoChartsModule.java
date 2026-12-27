package io.github.vakharwalad23.nalgocharts;

import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.turbomodule.core.interfaces.BindingsInstallerHolder;
import com.facebook.react.turbomodule.core.interfaces.TurboModuleWithJSIBindings;

/** Puts the engine in the JavaScript runtime. */
public class NalgoChartsModule extends NativeNalgoChartsSpec implements TurboModuleWithJSIBindings {
  static {
    System.loadLibrary("nalgocharts");
  }

  public NalgoChartsModule(ReactApplicationContext context) {
    super(context);
  }

  @Override
  public native BindingsInstallerHolder getBindingsInstaller();

  @Override
  public double abi() {
    return version();
  }

  private static native int version();
}
