cmake_minimum_required(VERSION 3.22)
project(nalgocharts CXX)

set(CMAKE_CXX_STANDARD 20)

find_package(fbjni REQUIRED CONFIG)
find_package(ReactAndroid REQUIRED CONFIG)
find_package(shopify_react-native-skia REQUIRED CONFIG)

add_library(nalgo_charts_ffi SHARED IMPORTED)
set_target_properties(nalgo_charts_ffi PROPERTIES
  IMPORTED_LOCATION "${CMAKE_SOURCE_DIR}/src/main/jniLibs/${ANDROID_ABI}/libnalgo_charts_ffi.so"
  IMPORTED_NO_SONAME TRUE)

# Skia's shared library hides its own functions. This one takes the few that make triangles from the
# same static library, which is why it hides them as well
add_library(skia STATIC IMPORTED)
set_target_properties(skia PROPERTIES
  IMPORTED_LOCATION "${SKIA_LIBS}/${ANDROID_ABI}/libskia.a")

add_library(nalgocharts SHARED src/main/cpp/module.cpp ../cpp/chart.cpp)

# Skia hands its headers on in one flat folder, where they do not find each other
target_include_directories(nalgocharts PRIVATE ../cpp)
target_include_directories(nalgocharts SYSTEM BEFORE PRIVATE
  "${SKIA_DIR}" "${SKIA_DIR}/skia" "${SKIA_DIR}/api" "${SKIA_DIR}/jsi" "${SKIA_DIR}/rnskia"
  "${SKIA_DIR}/utils")
target_compile_definitions(nalgocharts PRIVATE SK_BUILD_FOR_ANDROID SK_GL SK_GANESH)

include("${REACT_NATIVE_DIR}/ReactCommon/cmake-utils/react-native-flags.cmake")
target_compile_reactnative_options(nalgocharts PRIVATE)

target_link_libraries(nalgocharts
  fbjni::fbjni
  ReactAndroid::jsi
  ReactAndroid::reactnative
  shopify_react-native-skia::rnskia
  nalgo_charts_ffi
  skia)
target_link_options(nalgocharts PRIVATE
  "-Wl,-z,max-page-size=16384" "-Wl,--exclude-libs,ALL" "-Wl,--gc-sections")
