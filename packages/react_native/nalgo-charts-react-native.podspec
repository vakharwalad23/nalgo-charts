require "json"
require "pathname"

package = JSON.parse(File.read(File.join(__dir__, "package.json")))

checked = system("node", File.join(__dir__, "check-libraries.cjs"), "ios/")
raise "nalgo-charts-react-native: the engine is not the one of this release" unless checked

# The headers of Skia are found as Node finds the package, and named relative to the app, so that
# Podfile.lock is the same on every machine
script = "process.stdout.write(require('path').dirname(require.resolve('@shopify/react-native-skia/package.json')))"
app = Pod::Config.instance.installation_root.to_s
skia = Dir.chdir(app) { `node -e "#{script}"` }
raise "nalgo-charts-react-native needs @shopify/react-native-skia" if skia.empty?
skia = "$(PODS_ROOT)/../#{Pathname.new(skia).relative_path_from(Pathname.new(app))}/cpp"

Pod::Spec.new do |s|
  s.name = "nalgo-charts-react-native"
  s.version = package["version"]
  s.summary = package["description"]
  s.homepage = package["homepage"]
  s.license = package["license"]
  s.author = "Dhruv Vakharwala"
  s.source = { :git => "https://github.com/vakharwalad23/nalgo-charts.git", :tag => "v#{s.version}" }
  s.platforms = { :ios => "15.1" }
  s.source_files = "ios/*.{h,mm}", "cpp/*.{h,cpp}"
  s.vendored_frameworks = "ios/NalgoChartsEngine.xcframework"
  s.pod_target_xcconfig = {
    "CLANG_CXX_LANGUAGE_STANDARD" => "c++20",
    "GCC_PREPROCESSOR_DEFINITIONS" => "$(inherited) SK_METAL=1 SK_GANESH=1",
    "HEADER_SEARCH_PATHS" => "\"#{skia}\" \"#{skia}/skia\" \"#{skia}/api\" \"#{skia}/jsi\" \"#{skia}/rnskia\" \"#{skia}/utils\"",
  }
  s.dependency "react-native-skia"
  install_modules_dependencies(s)
end
