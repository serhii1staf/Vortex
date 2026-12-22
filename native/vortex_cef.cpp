#include "vortex_cef.h"

#include <windows.h>
#include <shellapi.h>

#include <atomic>
#include <cstdio>
#include <cstring>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_display_handler.h"
#include "include/cef_life_span_handler.h"
#include "include/cef_load_handler.h"
#include "include/cef_keyboard_handler.h"
#include "include/cef_request.h"
#include "include/cef_request_handler.h"

namespace {

void AppendLog(const std::string& text);

bool LaunchRobloxProtocol(const std::string& url) {
  // Only hand Roblox's documented custom URI schemes to Windows. Do not pass
  // arbitrary page-controlled schemes to ShellExecute.
  if (url.rfind("roblox-player:", 0) != 0 && url.rfind("roblox:", 0) != 0) {
    return false;
  }
  const int required = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS,
                                            url.c_str(), -1, nullptr, 0);
  if (required <= 1) {
    AppendLog("Не удалось разобрать ссылку запуска Roblox");
    return true;
  }
  std::vector<wchar_t> wide_url(static_cast<size_t>(required));
  if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, url.c_str(), -1,
                          wide_url.data(), required) == 0) {
    AppendLog("Не удалось преобразовать ссылку запуска Roblox");
    return true;
  }
  const auto result = reinterpret_cast<INT_PTR>(
      ShellExecuteW(nullptr, L"open", wide_url.data(), nullptr, nullptr,
                    SW_SHOWNORMAL));
  if (result <= 32) {
    AppendLog("Не удалось передать запуск Roblox Windows (ошибка " +
              std::to_string(result) + "). Проверьте, установлен ли Roblox.");
  } else {
    AppendLog("Ссылка запуска передана установленному клиенту Roblox");
  }
  return true;
}

std::mutex g_error_mutex;
std::string g_error;
std::mutex g_log_mutex;
std::string g_log;
std::mutex g_title_mutex;
std::string g_title;
std::vector<std::string> g_switches;
std::atomic<bool> g_initialized{false};
std::atomic<bool> g_monitor{false};
std::atomic<int32_t> g_browser_ready{0};
std::atomic<int32_t> g_browser_pending{0};
std::atomic<bool> g_close_requested{false};
std::atomic<int32_t> g_load_state{0};
std::atomic<int32_t> g_fps{0};
std::atomic<int32_t> g_frame_time_us{0};
std::atomic<int32_t> g_input_latency_us{0};
std::atomic<int32_t> g_last_error{0};
std::atomic<int32_t> g_fullscreen{0};
std::mutex g_browser_mutex;
HWND g_main_hwnd = nullptr;

void AppendLog(const std::string& text) {
  // Keep a bounded in-memory ring for the native journal window. CEF's own
  // log_file receives the full Chromium log; stderr remains useful for the
  // console bootstrap and for diagnosing a GUI process with no console.
  std::lock_guard<std::mutex> lock(g_log_mutex);
  if (g_log.size() > 65536) {
    g_log.erase(0, g_log.size() - 49152);
  }
  g_log += text;
  g_log.push_back('\n');
  if (g_log.size() > 65536) {
    g_log.erase(0, g_log.size() - 65536);
  }
  std::fprintf(stderr, "[Vortex CEF] %s\n", text.c_str());
}

void SetError(const std::string& error) {
  {
    std::lock_guard<std::mutex> lock(g_error_mutex);
    g_error = error;
  }
  if (!error.empty()) AppendLog("ERROR: " + error);
}

std::vector<std::string> SplitSwitches(const char* input) {
  std::vector<std::string> result;
  if (!input) return result;
  std::string line;
  for (const char* p = input;; ++p) {
    if (*p == '\n' || *p == '\r' || *p == '\0') {
      if (!line.empty()) {
        result.push_back(line);
        line.clear();
      }
      if (*p == '\0') break;
    } else {
      line.push_back(*p);
    }
  }
  return result;
}

// The meter is injected only when the user enabled monitoring. It measures
// rAF delivery and event-to-next-frame latency; it does not claim to measure
// GPU presentation latency or guarantee a target frame rate.
constexpr char kMeterScript[] = R"JS(
(() => {
  if (window.__vortexMeter) return;
  window.__vortexMeter = true;
  let frames = 0;
  let last = performance.now();
  let inputPending = false;
  let inputAt = 0;
  const markInput = () => {
    if (!inputPending) {
      inputPending = true;
      inputAt = performance.now();
    }
  };
  addEventListener('pointerdown', markInput, {capture: true, passive: true});
  addEventListener('keydown', markInput, {capture: true});
  const tick = (now) => {
    frames++;
    if (inputPending && now >= inputAt) {
      const latency = Math.max(0, Math.round((now - inputAt) * 1000));
      console.log('VORTEX_INPUT:' + latency);
      inputPending = false;
    }
    if (now - last >= 1000) {
      const elapsed = now - last;
      const fps = Math.round(frames * 1000 / elapsed);
      const frameUs = Math.round(elapsed * 1000 / Math.max(1, frames));
      console.log('VORTEX_FPS:' + fps + ':' + frameUs);
      frames = 0;
      last = now;
    }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
})();
)JS";

class VortexApp : public CefApp {
 public:
  void OnBeforeCommandLineProcessing(
      const CefString& process_type,
      CefRefPtr<CefCommandLine> command_line) override {
    const std::string type = process_type.ToString();
    // These are known Chromium switches. Avoid changing utility/sandbox
    // helper processes, where command-line mutation is not safe.
    if (!type.empty() && type != "gpu-process" && type != "renderer") return;
    for (const auto& item : g_switches) {
      const auto separator = item.find('=');
      if (separator == std::string::npos) {
        command_line->AppendSwitch(item);
      } else {
        command_line->AppendSwitchWithValue(item.substr(0, separator),
                                            item.substr(separator + 1));
      }
    }
  }

 private:
  IMPLEMENT_REFCOUNTING(VortexApp);
};

class VortexClient : public CefClient,
                     public CefDisplayHandler,
                     public CefLifeSpanHandler,
                     public CefLoadHandler,
                     public CefKeyboardHandler,
                     public CefRequestHandler {
 public:
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }

  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser,
                      CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefRequest> request,
                      bool user_gesture,
                      bool is_redirect) override {
    (void)browser;
    (void)frame;
    (void)is_redirect;
    const std::string url = request ? request->GetURL().ToString() : std::string();
    if (url.rfind("roblox-player:", 0) == 0 || url.rfind("roblox:", 0) == 0) {
      if (user_gesture) {
        LaunchRobloxProtocol(url);
      } else {
        AppendLog("Автоматический запуск Roblox без действия пользователя заблокирован");
      }
      return true;
    }
    // Do not let arbitrary native protocols escape the embedded browser.
    if (url.find(":") != std::string::npos &&
        url.rfind("http://", 0) != 0 && url.rfind("https://", 0) != 0) {
      AppendLog("Заблокирована неподдерживаемая внешняя схема ссылки");
      return true;
    }
    return false;
  }

  CefRefPtr<CefBrowser> GetBrowser() {
    std::lock_guard<std::mutex> lock(g_browser_mutex);
    return g_browser;
  }

  bool OnPreKeyEvent(CefRefPtr<CefBrowser> browser,
                     const CefKeyEvent& event,
                     CefEventHandle os_event,
                     bool* is_keyboard_shortcut) override {
    (void)browser;
    (void)os_event;
    (void)is_keyboard_shortcut;
    if (event.windows_key_code == VK_F11 &&
        (event.type == KEYEVENT_RAWKEYDOWN || event.type == KEYEVENT_KEYDOWN)) {
      // WM_APP + 4 is WM_APP_TOGGLE_FULLSCREEN in the Rust Win32 layer.
      // Posting keeps the CEF UI thread responsive and avoids re-entering
      // native window layout from a keyboard callback.
      if (g_main_hwnd) PostMessageW(g_main_hwnd, 0x8004, 0, 0);
      return true;
    }
    return false;
  }

  void OnTitleChange(CefRefPtr<CefBrowser> browser,
                     const CefString& title) override {
    std::lock_guard<std::mutex> lock(g_title_mutex);
    g_title = title.ToString();
  }

  bool OnConsoleMessage(CefRefPtr<CefBrowser> browser,
                        cef_log_severity_t level,
                        const CefString& message,
                        const CefString& source,
                        int line) override {
    const std::string text = message.ToString();
    int fps = 0;
    int frame_us = 0;
    int input_us = 0;
    if (std::sscanf(text.c_str(), "VORTEX_FPS:%d:%d", &fps, &frame_us) == 2) {
      g_fps.store(fps < 0 ? 0 : fps);
      g_frame_time_us.store(frame_us < 0 ? 0 : frame_us);
      return true;
    }
    if (std::sscanf(text.c_str(), "VORTEX_INPUT:%d", &input_us) == 1) {
      g_input_latency_us.store(input_us < 0 ? 0 : input_us);
      return true;
    }
    (void)level;
    AppendLog("console [" + source.ToString() + ":" + std::to_string(line) +
              "] " + text);
    return false;
  }

  void OnFullscreenModeChange(CefRefPtr<CefBrowser> browser,
                              bool fullscreen) override {
    g_fullscreen.store(fullscreen ? 1 : 0);
  }

  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override {
    {
      std::lock_guard<std::mutex> lock(g_browser_mutex);
      g_browser = browser;
    }
    g_browser_pending.store(0);
    g_browser_ready.store(1);
    g_load_state.store(0);
    g_last_error.store(0);
    AppendLog("Окно игры создано");
    if (g_close_requested.load()) {
      browser->GetHost()->CloseBrowser(true);
    }
  }

  bool OnBeforePopup(CefRefPtr<CefBrowser> browser,
                     CefRefPtr<CefFrame> frame,
                     int popup_id,
                     const CefString& target_url,
                     const CefString& target_frame_name,
                     CefLifeSpanHandler::WindowOpenDisposition target_disposition,
                     bool user_gesture,
                     const CefPopupFeatures& popup_features,
                     CefWindowInfo& window_info,
                     CefRefPtr<CefClient>& client,
                     CefBrowserSettings& settings,
                     CefRefPtr<CefDictionaryValue>& extra_info,
                     bool* no_javascript_access) override {
    // Keep game/login links usable without creating unmanaged popup windows:
    // route normal web popups into the current browser tab instead.
    const std::string url = target_url.ToString();
    if (url.rfind("https://", 0) == 0 || url.rfind("http://", 0) == 0) {
      if (browser && browser->GetMainFrame()) {
        browser->GetMainFrame()->LoadURL(target_url);
        AppendLog("Открыта ссылка из всплывающего окна в текущей вкладке: " + url);
      }
    } else if (url.rfind("roblox-player:", 0) == 0 ||
               url.rfind("roblox:", 0) == 0) {
      if (user_gesture) {
        LaunchRobloxProtocol(url);
      } else {
        AppendLog("Всплывающий запуск Roblox без действия пользователя заблокирован");
      }
    } else if (!url.empty()) {
      AppendLog("Ссылка во всплывающем окне с неподдерживаемой схемой пропущена");
    }
    (void)frame;
    (void)popup_id;
    (void)target_frame_name;
    (void)target_disposition;
    (void)user_gesture;
    (void)popup_features;
    (void)window_info;
    (void)client;
    (void)settings;
    (void)extra_info;
    (void)no_javascript_access;
    return true;
  }

  bool DoClose(CefRefPtr<CefBrowser> browser) override {
    // A close requested by CEF (for example, a renderer or child window)
    // must be routed to the owner window. Handle it here instead of letting
    // Chromium destroy only the browser and leaving Vortex in a half-closed
    // state. Programmatic library/shutdown closes set g_close_requested first.
    (void)browser;
    if (g_close_requested.load()) return false;
    if (g_main_hwnd) PostMessageW(g_main_hwnd, WM_CLOSE, 0, 0);
    return true;
  }

  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override {
    {
      std::lock_guard<std::mutex> lock(g_browser_mutex);
      g_browser = nullptr;
    }
    g_browser_ready.store(0);
    g_browser_pending.store(0);
    g_close_requested.store(false);
    g_load_state.store(0);
    g_fps.store(0);
    g_frame_time_us.store(0);
    g_input_latency_us.store(0);
    g_fullscreen.store(0);
  }

  void OnLoadStart(CefRefPtr<CefBrowser> browser,
                   CefRefPtr<CefFrame> frame,
                   TransitionType transition_type) override {
    if (!frame->IsMain()) return;
    g_load_state.store(0);
    AppendLog("Загрузка: " + frame->GetURL().ToString());
  }

  void OnLoadEnd(CefRefPtr<CefBrowser> browser,
                 CefRefPtr<CefFrame> frame,
                 int http_status_code) override {
    if (!frame->IsMain()) return;
    const std::string url = frame->GetURL().ToString();
    if (http_status_code >= 400) {
      g_load_state.store(2);
      g_last_error.store(http_status_code);
      SetError("HTTP " + std::to_string(http_status_code) + " (" + url + ")");
    } else {
      g_load_state.store(1);
      g_last_error.store(0);
      SetError("");
    }
    AppendLog("Загрузка завершена: " + url + " (HTTP " +
              std::to_string(http_status_code) + ")");
    if (g_monitor.load() && g_load_state.load() == 1) {
      frame->ExecuteJavaScript(kMeterScript, "", 0);
    }
  }

  void OnLoadError(CefRefPtr<CefBrowser> browser,
                   CefRefPtr<CefFrame> frame,
                   ErrorCode error_code,
                   const CefString& error_text,
                   const CefString& failed_url) override {
    if (!frame->IsMain()) return;
    g_load_state.store(2);
    g_last_error.store(static_cast<int32_t>(error_code));
    SetError(error_text.ToString() + " (" + failed_url.ToString() + ")");
    AppendLog("Ошибка загрузки: " + error_text.ToString() + " (" +
              failed_url.ToString() + ")");
  }

 private:
  CefRefPtr<CefBrowser> g_browser;
  IMPLEMENT_REFCOUNTING(VortexClient);
};

CefRefPtr<VortexApp> g_app;
CefRefPtr<VortexClient> g_client;

}  // namespace

extern "C" {

int32_t VORTEX_CEF_CALL vortex_cef_execute_process(void* instance,
                                                    int32_t allow_no_sandbox,
                                                    void* sandbox_info) {
  CefMainArgs args(reinterpret_cast<HINSTANCE>(instance));
  // M138+ bootstrap.exe owns the sandbox object and passes it to the client
  // DLL. Do not create a second sandbox object in this adapter DLL. The
  // explicit diagnostic override must also discard the bootstrap object.
  void* effective_sandbox_info = allow_no_sandbox ? nullptr : sandbox_info;
  // Subprocesses need the same app object as the browser process so CEF can
  // deliver command-line and logging callbacks. Passing nullptr here silently
  // disables VortexApp::OnBeforeCommandLineProcessing in child processes.
  if (!g_app) g_app = new VortexApp;
  return CefExecuteProcess(args, g_app.get(), effective_sandbox_info);
}

int32_t VORTEX_CEF_CALL vortex_cef_sandbox_available(void) {
#if defined(CEF_USE_BOOTSTRAP)
  return 1;
#else
  return 0;
#endif
}

int32_t VORTEX_CEF_CALL vortex_cef_initialize(
    void* instance,
    const wchar_t* cache_path,
    const wchar_t* root_cache_path,
    const wchar_t* log_file,
    const char* switches,
    int32_t allow_no_sandbox,
    void* sandbox_info) {
  if (g_initialized.load()) {
    SetError("CEF is already initialized");
    return 0;
  }
  g_switches = SplitSwitches(switches);
  SetError("");

  CefMainArgs args(reinterpret_cast<HINSTANCE>(instance));
  CefSettings settings;
  settings.size = sizeof(settings);
  // Keep the browser UI thread on the same thread as CefInitialize and the
  // native Win32 message loop. All browser creation, navigation and shutdown
  // calls from the Rust client then run on CEF's UI thread. With a separate
  // CEF UI thread these cross-thread calls were intermittent and could fail
  // during initialization or close.
  settings.multi_threaded_message_loop = 0;
  settings.windowless_rendering_enabled = 0;
  settings.external_message_pump = 0;
  settings.persist_session_cookies = 0;
  settings.log_severity = LOGSEVERITY_INFO;
  CefString(&settings.user_agent_product) = "Vortex";
  CefString(&settings.locale) = "ru-RU";
  CefString(&settings.accept_language_list) = "ru-RU,ru;q=0.9,en;q=0.8";
  if (cache_path) CefString(&settings.cache_path) = cache_path;
  if (root_cache_path) CefString(&settings.root_cache_path) = root_cache_path;
  if (log_file) CefString(&settings.log_file) = log_file;

#if !defined(CEF_USE_BOOTSTRAP)
  if (!allow_no_sandbox) {
    SetError("This CEF build has no Windows sandbox support; refusing to start unsandboxed");
    return 0;
  }
#endif
  if (!sandbox_info && !allow_no_sandbox) {
    SetError("Bootstrap did not provide sandbox information; refusing to start unsandboxed");
    return 0;
  }
  settings.no_sandbox = allow_no_sandbox ? 1 : 0;
  void* effective_sandbox_info = allow_no_sandbox ? nullptr : sandbox_info;

  g_app = new VortexApp;
  if (!CefInitialize(args, settings, g_app.get(), effective_sandbox_info)) {
    // Keep the generic error for the existing UI, but also emit a distinct
    // diagnostic line so the Chromium log can be correlated with this failure.
    AppendLog("CefInitialize failed; check cef.log and the staged CEF resources");
    SetError("CefInitialize failed");
    g_app = nullptr;
    return 0;
  }
  AppendLog("CEF initialized on the native UI thread");
  g_initialized.store(true);
  return 1;
}

void VORTEX_CEF_CALL vortex_cef_do_message_loop_work(void) {
  if (g_initialized.load()) CefDoMessageLoopWork();
}

int32_t VORTEX_CEF_CALL vortex_cef_create_browser(void* hwnd,
                                                   const wchar_t* url,
                                                   int32_t webgl_enabled,
                                                   int32_t monitor_enabled) {
  if (!g_initialized.load() || !hwnd || !url) {
    SetError("Invalid browser creation arguments");
    return 0;
  }
  g_main_hwnd = reinterpret_cast<HWND>(hwnd);
  if (!g_client) g_client = new VortexClient;
  g_monitor.store(monitor_enabled != 0);
  {
    std::lock_guard<std::mutex> lock(g_title_mutex);
    g_title.clear();
  }
  g_browser_ready.store(0);
  g_browser_pending.store(1);
  g_close_requested.store(false);
  g_load_state.store(0);
  g_last_error.store(0);
  g_fps.store(0);
  g_frame_time_us.store(0);
  g_input_latency_us.store(0);
  g_fullscreen.store(0);

  CefWindowInfo window_info;
  CefRect bounds(0, 0, 1, 1);
  window_info.SetAsChild(reinterpret_cast<CefWindowHandle>( hwnd ), bounds);
  window_info.runtime_style = CEF_RUNTIME_STYLE_ALLOY;
  CefBrowserSettings browser_settings;
  browser_settings.webgl = webgl_enabled ? STATE_ENABLED : STATE_DISABLED;
  browser_settings.background_color = 0xFF141414;
  const bool created = CefBrowserHost::CreateBrowser(
      window_info, g_client, CefString(url), browser_settings, nullptr, nullptr);
  if (!created) {
    g_browser_pending.store(0);
    SetError("CefBrowserHost::CreateBrowser failed");
  } else {
    AppendLog("Создание окна игры: " + CefString(url).ToString());
  }
  return created ? 1 : 0;
}

int32_t VORTEX_CEF_CALL vortex_cef_try_close_browser(void) {
  if (!g_client) return 1;
  CefRefPtr<CefBrowser> browser = g_client->GetBrowser();
  if (!browser) {
    if (g_browser_pending.load()) g_close_requested.store(true);
    return 1;
  }
  return browser->GetHost()->TryCloseBrowser() ? 1 : 0;
}

void* VORTEX_CEF_CALL vortex_cef_get_browser_hwnd(void) {
  if (!g_client) return nullptr;
  CefRefPtr<CefBrowser> browser = g_client->GetBrowser();
  if (!browser) return nullptr;
  return browser->GetHost()->GetWindowHandle();
}

int32_t VORTEX_CEF_CALL vortex_cef_navigation(void) {
  if (!g_initialized.load() || !g_client) return 0;
  CefRefPtr<CefBrowser> browser = g_client->GetBrowser();
  if (!browser) return 0;
  return (browser->CanGoBack() ? 1 : 0) | (browser->CanGoForward() ? 2 : 0);
}

void VORTEX_CEF_CALL vortex_cef_go_back(void) {
  if (!g_initialized.load() || !g_client) return;
  CefRefPtr<CefBrowser> browser = g_client->GetBrowser();
  if (!browser) return;
  if (browser->CanGoBack()) browser->GoBack();
}

void VORTEX_CEF_CALL vortex_cef_go_forward(void) {
  if (!g_initialized.load() || !g_client) return;
  CefRefPtr<CefBrowser> browser = g_client->GetBrowser();
  if (!browser) return;
  if (browser->CanGoForward()) browser->GoForward();
}

void VORTEX_CEF_CALL vortex_cef_close_browser(int32_t force_close) {
  if (!g_client) return;
  g_close_requested.store(true);
  CefRefPtr<CefBrowser> browser = g_client->GetBrowser();
  if (browser) {
    browser->GetHost()->CloseBrowser(force_close != 0);
  } else if (!g_browser_pending.load()) {
    g_close_requested.store(false);
  }
}

void VORTEX_CEF_CALL vortex_cef_shutdown(void) {
  if (!g_initialized.load()) return;
  // Keep the application and client alive while CEF tears down its browsers.
  // Clearing them first can leave shutdown callbacks without a valid client.
  CefShutdown();
  g_initialized.store(false);
  g_main_hwnd = nullptr;
  g_client = nullptr;
  g_app = nullptr;
}

void VORTEX_CEF_CALL vortex_cef_get_stats(VortexStats* stats) {
  if (!stats) return;
  stats->browser_ready = g_browser_ready.load();
  stats->browser_pending = g_browser_pending.load();
  stats->load_state = g_load_state.load();
  stats->fps = g_fps.load();
  stats->frame_time_us = g_frame_time_us.load();
  stats->input_latency_us = g_input_latency_us.load();
  stats->last_error = g_last_error.load();
  stats->fullscreen = g_fullscreen.load();
}

int32_t VORTEX_CEF_CALL vortex_cef_get_title(char* buffer, int32_t capacity) {
  std::string title;
  {
    std::lock_guard<std::mutex> lock(g_title_mutex);
    title = g_title;
  }
  if (buffer && capacity > 0) {
    const size_t count = title.size() < static_cast<size_t>(capacity - 1)
                             ? title.size()
                             : static_cast<size_t>(capacity - 1);
    std::memcpy(buffer, title.data(), count);
    buffer[count] = '\0';
  }
  return static_cast<int32_t>(title.size());
}

int32_t VORTEX_CEF_CALL vortex_cef_get_log(char* buffer, int32_t capacity) {
  std::lock_guard<std::mutex> lock(g_log_mutex);
  if (buffer && capacity > 0) {
    const size_t available = static_cast<size_t>(capacity - 1);
    const size_t count = g_log.size() < available ? g_log.size() : available;
    const size_t offset = g_log.size() - count;
    if (count > 0) std::memcpy(buffer, g_log.data() + offset, count);
    buffer[count] = '\0';
  }
  return static_cast<int32_t>(g_log.size());
}

const char* VORTEX_CEF_CALL vortex_cef_last_error(void) {
  thread_local std::string copy;
  std::lock_guard<std::mutex> lock(g_error_mutex);
  copy = g_error;
  return copy.c_str();
}

}  // extern "C"
