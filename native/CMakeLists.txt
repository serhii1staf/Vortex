cmake_minimum_required(VERSION 3.21)
project(vortex_cef LANGUAGES C CXX)

set(CEF_ROOT "" CACHE PATH "CEF minimal binary distribution root")
if(NOT CEF_ROOT AND DEFINED ENV{CEF_ROOT})
  set(CEF_ROOT "$ENV{CEF_ROOT}")
endif()
if(NOT CEF_ROOT)
  message(FATAL_ERROR "Set CEF_ROOT to the CEF windows64 minimal distribution")
endif()
get_filename_component(CEF_ROOT "${CEF_ROOT}" ABSOLUTE)
# Some CEF minimal archives omit the bootstrap directory. Install the
# version-matched, placeholder-free CMake modules next to the distribution.
file(MAKE_DIRECTORY "${CEF_ROOT}/cmake")
file(COPY "${CMAKE_CURRENT_SOURCE_DIR}/cmake/"
     DESTINATION "${CEF_ROOT}/cmake")
set(CMAKE_MODULE_PATH "${CMAKE_MODULE_PATH};${CEF_ROOT}/cmake")
find_package(CEF REQUIRED)

# The binary distribution supplies the wrapper target and all platform flags.
add_subdirectory("${CEF_LIBCEF_DLL_WRAPPER_PATH}"
                 "${CMAKE_CURRENT_BINARY_DIR}/libcef_dll_wrapper")
ADD_LOGICAL_TARGET("libcef_lib" "${CEF_LIB_DEBUG}" "${CEF_LIB_RELEASE}")

# Rust resolves this C ABI with GetProcAddress. An MSVC shared library does
# not export unannotated extern "C" functions by default, so publish the exact
# undecorated names explicitly (the supported Windows build is x86_64).
add_library(vortex_cef SHARED vortex_cef.cpp vortex_cef.def)
add_dependencies(vortex_cef libcef_dll_wrapper)
# Use CEF's own Windows defines, include path and shared-library linker flags.
# M138+ defines CEF_USE_BOOTSTRAP through these CEF variables: the prebuilt
# launcher owns cef_sandbox, so there is no cef_sandbox_lib to link here.
SET_LIBRARY_TARGET_PROPERTIES(vortex_cef)
target_include_directories(vortex_cef PRIVATE "${CEF_ROOT}")
target_compile_features(vortex_cef PRIVATE cxx_std_17)
target_link_libraries(vortex_cef PRIVATE libcef_lib libcef_dll_wrapper ${CEF_STANDARD_LIBS} shell32)
set_target_properties(vortex_cef PROPERTIES
  PREFIX ""
  OUTPUT_NAME "vortex_cef"
  RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/bin"
  LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/bin"
)
