cmake_minimum_required(VERSION 3.22)
project(tom_jni C)

# libtom_core.a comes from scripts/build-core.sh (cargo ndk), one per ABI under android/core-out/<abi>/.
add_library(tom_core STATIC IMPORTED)
set_target_properties(tom_core PROPERTIES IMPORTED_LOCATION ${CMAKE_CURRENT_SOURCE_DIR}/../../../../core-out/${ANDROID_ABI}/libtom_core.a)

add_library(tom_jni SHARED tom_jni.c)
# The direct edition's extra exports and mixer (src/direct); the Play edition is built without them.
option(TOM_DIRECT "build the direct edition's functions" OFF)
if(TOM_DIRECT)
  target_sources(tom_jni PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../../direct/cpp/tom_jni_plus.c)
endif()
target_include_directories(tom_jni PRIVATE ${CMAKE_CURRENT_SOURCE_DIR} ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../core/include)
target_link_libraries(tom_jni tom_core log m dl)
# 16 KB page sizes (Android 15+): the NDK's default for r28+, spelled out for older NDKs.
# Only the JNI functions are exported, so engine functions an edition does not call are left out of its library.
target_link_options(tom_jni PRIVATE -Wl,-z,max-page-size=16384 -Wl,--exclude-libs,ALL -Wl,--gc-sections)
