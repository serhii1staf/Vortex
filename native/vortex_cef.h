#pragma once

#include <stdint.h>

#ifdef _WIN32
#define VORTEX_CEF_CALL __cdecl
#else
#define VORTEX_CEF_CALL
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VortexStats {
  int32_t browser_ready;
  int32_t browser_pending;
  int32_t load_state;  // 0 = loading, 1 = loaded, 2 = error
  int32_t fps;
  int32_t frame_time_us;
  int32_t input_latency_us;
  int32_t last_error;
  int32_t fullscreen;
} VortexStats;

// Called before any Rust/Win32 initialization. Returns -1 for the browser
// process and a non-negative exit code for a CEF subprocess.
int32_t VORTEX_CEF_CALL vortex_cef_execute_process(void* instance,
                                                    int32_t allow_no_sandbox,
                                                    void* sandbox_info);
int32_t VORTEX_CEF_CALL vortex_cef_sandbox_available(void);
int32_t VORTEX_CEF_CALL vortex_cef_initialize(
    void* instance,
    const wchar_t* cache_path,
    const wchar_t* root_cache_path,
    const wchar_t* log_file,
    const char* switches,
    int32_t allow_no_sandbox,
    void* sandbox_info);
void VORTEX_CEF_CALL vortex_cef_do_message_loop_work(void);
int32_t VORTEX_CEF_CALL vortex_cef_create_browser(void* hwnd,
                                                   const wchar_t* url,
                                                   int32_t webgl_enabled,
                                                   int32_t monitor_enabled);
int32_t VORTEX_CEF_CALL vortex_cef_try_close_browser(void);
void* VORTEX_CEF_CALL vortex_cef_get_browser_hwnd(void);
int32_t VORTEX_CEF_CALL vortex_cef_navigation(void);
void VORTEX_CEF_CALL vortex_cef_go_back(void);
void VORTEX_CEF_CALL vortex_cef_go_forward(void);
void VORTEX_CEF_CALL vortex_cef_close_browser(int32_t force_close);
void VORTEX_CEF_CALL vortex_cef_shutdown(void);
void VORTEX_CEF_CALL vortex_cef_get_stats(VortexStats* stats);
int32_t VORTEX_CEF_CALL vortex_cef_get_title(char* buffer, int32_t capacity);
int32_t VORTEX_CEF_CALL vortex_cef_get_log(char* buffer, int32_t capacity);
const char* VORTEX_CEF_CALL vortex_cef_last_error(void);

#ifdef __cplusplus
}
#endif
