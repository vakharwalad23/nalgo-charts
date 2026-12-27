#include <ReactCommon/BindingsInstallerHolder.h>
#include <fbjni/fbjni.h>

#include "chart.h"

namespace {

using facebook::react::BindingsInstallerHolder;

struct Module : facebook::jni::JavaClass<Module> {
  static constexpr auto kJavaDescriptor = "Lio/github/vakharwalad23/nalgocharts/NalgoChartsModule;";

  static facebook::jni::local_ref<BindingsInstallerHolder::javaobject>
  installer(facebook::jni::alias_ref<Module>) {
    return BindingsInstallerHolder::newObjectCxxArgs(
        [](facebook::jsi::Runtime &rt, const std::shared_ptr<facebook::react::CallInvoker> &) {
          nalgocharts::install(rt);
        });
  }

  static jint version(facebook::jni::alias_ref<facebook::jni::JClass>) {
    return static_cast<jint>(nalgo_chart_abi());
  }
};

} // namespace

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *) {
  return facebook::jni::initialize(vm, [] {
    Module::javaClassStatic()->registerNatives({
        makeNativeMethod("getBindingsInstaller", Module::installer),
        makeNativeMethod("version", Module::version),
    });
  });
}
