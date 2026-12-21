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

add_library(vortex_cef SHARED vortex_cef.cpp)
add_dependencies(vortex_cef libcef_dll_wrapper)
# Use CEF's own Windows defines, include path and linker flags. In particular,
# the Windows CEF variables do not add CEF_USE_SANDBOX automatically.
SET_COMMON_TARGET_PROPERTIES(vortex_cef)
target_include_directories(vortex_cef PRIVATE "${CEF_ROOT}")
target_compile_features(vortex_cef PRIVATE cxx_std_17)
if(USE_SANDBOX)
  target_compile_definitions(vortex_cef PRIVATE CEF_USE_SANDBOX)
endif()
target_link_libraries(vortex_cef PRIVATE libcef_lib libcef_dll_wrapper ${CEF_STANDARD_LIBS})
if(USE_SANDBOX)
  ADD_LOGICAL_TARGET("cef_sandbox_lib" "${CEF_SANDBOX_LIB_DEBUG}" "${CEF_SANDBOX_LIB_RELEASE}")
  target_link_libraries(vortex_cef PRIVATE cef_sandbox_lib ${CEF_SANDBOX_STANDARD_LIBS})
endif()
set_target_properties(vortex_cef PROPERTIES
  PREFIX ""
  OUTPUT_NAME "vortex_cef"
  RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/bin"
  LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/bin"
)
