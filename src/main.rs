#![windows_subsystem = "windows"]

mod engine;
mod playlist;
mod renderer;
mod shortcuts;
mod storage;

use std::cell::RefCell;
use std::env;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, ValidateRect, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, FileOpenDialog, IFileOpenDialog,
    FOS_FILEMUSTEXIST, HDROP, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use engine::{MediaEngine, EVT_ENDED, EVT_ERROR, EVT_LOADED, EVT_STATE_CHANGED, WM_ENGINE_EVENT};
use playlist::Playlist;
use renderer::{ControlBarLayout, HistoryItemView, HitTarget, Renderer, UiSnapshot};
use shortcuts::{format_duration, map_keydown, PlayerAction};
use storage::PersistedState;

const SPEED_PRESETS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const TIMER_UI_TICK: usize = 1;
const DRAWER_HIDE_DELAY: Duration = Duration::from_millis(500);
const LEFT_TRIGGER_PX: f32 = 24.0;

#[derive(Debug, Clone)]
enum DeferredOp {
    OpenFileDialog,
    ToggleFullscreen,
    Quit,
}

struct AppState {
    hwnd: HWND,
    engine: MediaEngine,
    renderer: Renderer,
    playlist: Playlist,
    persisted: PersistedState,
    always_on_top: bool,
    fullscreen: bool,
    saved_placement: WINDOWPLACEMENT,
    saved_style: u32,
    last_mouse_move: Instant,
    mouse_pos: (f32, f32),
    mouse_in_client: bool,
    tracking_leave: bool,
    hover_target: HitTarget,
    dragging_seek: bool,
    dragging_volume: bool,
    drawer_open: bool,
    drawer_leave_at: Option<Instant>,
    drawer_scroll: usize,
    osd_text: Option<String>,
    osd_until: Instant,
    cursor_hidden: bool,
    pending_resize: Option<(u32, u32)>,
}

impl AppState {
    fn show_osd(&mut self, text: impl Into<String>) {
        self.osd_text = Some(text.into());
        self.osd_until = Instant::now() + Duration::from_millis(1350);
    }

    fn open_path(&mut self, path: &Path) {
        self.playlist.load_from_file(path);
        self.load_current_playlist_item();
    }

    fn load_current_playlist_item(&mut self) {
        if let Some(path) = self.playlist.current().cloned() {
            match self.engine.load_file(&path) {
                Ok(()) => {
                    self.persisted.record_played(&path);
                    self.persisted.save();
                    let title = self.playlist.current_title();
                    self.update_window_title(&title);
                    self.show_osd(title);
                    self.last_mouse_move = Instant::now();
                }
                Err(_) => {
                    self.show_osd("Formato no compatible");
                }
            }
        }
        self.update_power_state();
    }

    fn update_window_title(&self, title: &str) {
        let pos = self.playlist.position_label();
        let full = if pos.is_empty() {
            format!("{title} — Velox Player")
        } else {
            format!("{title} [{pos}] — Velox Player")
        };
        let wide = HSTRING::from(full);
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &wide);
        }
    }

    fn update_power_state(&self) {
        let playing = self.engine.has_source() && !self.engine.is_paused();
        unsafe {
            if playing {
                let flags = if self.engine.has_video() {
                    ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
                } else {
                    ES_CONTINUOUS | ES_SYSTEM_REQUIRED
                };
                SetThreadExecutionState(flags);
            } else {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
    }

    fn save_audio_prefs(&mut self) {
        self.persisted.volume = self.engine.volume();
        self.persisted.muted = self.engine.is_muted();
        self.persisted.compressor_enabled = self.engine.is_compressor_enabled();
        self.persisted.save();
    }

    fn handle_action(&mut self, action: PlayerAction) -> Option<DeferredOp> {
        self.last_mouse_move = Instant::now();
        match action {
            PlayerAction::TogglePlayPause => {
                if !self.engine.has_source() {
                    return Some(DeferredOp::OpenFileDialog);
                }
                if let Ok(playing) = self.engine.toggle_play_pause() {
                    self.show_osd(if playing { "Reproduciendo" } else { "Pausa" });
                    self.update_power_state();
                }
            }
            PlayerAction::SeekRelative(delta) => {
                if self.engine.has_source() && self.engine.seek_relative(delta).is_ok() {
                    let t = self.engine.current_time();
                    let sign = if delta >= 0.0 { "+" } else { "" };
                    self.show_osd(format!("{sign}{}s  ({})", delta as i32, format_duration(t)));
                }
            }
            PlayerAction::SeekPercent(pct) => {
                let dur = self.engine.duration();
                if dur > 0.0 {
                    let target = dur * ((pct as f64) / 100.0);
                    if self.engine.seek(target).is_ok() {
                        self.show_osd(format!("{pct}%  ({})", format_duration(target)));
                    }
                }
            }
            PlayerAction::FrameStep(forward) => {
                if self.engine.frame_step(forward).is_ok() {
                    self.show_osd(if forward { "Cuadro +1" } else { "Cuadro -1" });
                }
            }
            PlayerAction::AdjustVolume(delta) => {
                let next = self.engine.volume() + delta;
                if let Ok(v) = self.engine.set_volume(next) {
                    if self.engine.is_muted() && v > 0.0 {
                        let _ = self.engine.toggle_mute();
                    }
                    self.save_audio_prefs();
                    self.show_osd(format!("Volumen {}%", (v * 100.0).round() as i32));
                }
            }
            PlayerAction::ToggleMute => {
                if let Ok(muted) = self.engine.toggle_mute() {
                    self.save_audio_prefs();
                    self.show_osd(if muted { "Silenciado" } else { "Sonido activado" });
                }
            }
            PlayerAction::ToggleCompressor => {
                let active = self.engine.toggle_compressor();
                self.save_audio_prefs();
                self.show_osd(if active {
                    "Compresor 0 dB: Activado"
                } else {
                    "Compresor 0 dB: Desactivado"
                });
            }
            PlayerAction::ToggleHistory => {
                self.drawer_open = !self.drawer_open;
                self.drawer_leave_at = None;
            }
            PlayerAction::ToggleFullscreen => {
                return Some(DeferredOp::ToggleFullscreen);
            }
            PlayerAction::ExitFullscreen => {
                if self.fullscreen {
                    return Some(DeferredOp::ToggleFullscreen);
                }
            }
            PlayerAction::AdjustSpeed(delta) => {
                let next = self.engine.playback_rate() + delta;
                if let Ok(r) = self.engine.set_playback_rate(next) {
                    self.show_osd(format!("Velocidad {r:.2}x"));
                }
            }
            PlayerAction::ResetSpeed => {
                if let Ok(r) = self.engine.set_playback_rate(1.0) {
                    self.show_osd(format!("Velocidad {r:.2}x"));
                }
            }
            PlayerAction::NextTrack => {
                if self.playlist.next().is_some() {
                    self.load_current_playlist_item();
                } else {
                    self.show_osd("Fin de la carpeta");
                }
            }
            PlayerAction::PrevTrack => {
                if self.playlist.prev().is_some() {
                    self.load_current_playlist_item();
                } else {
                    self.show_osd("Inicio de la carpeta");
                }
            }
            PlayerAction::ToggleLoop => {
                if let Ok(looping) = self.engine.toggle_loop() {
                    self.show_osd(if looping { "Repetir: Sí" } else { "Repetir: No" });
                }
            }
            PlayerAction::ToggleAlwaysOnTop => {
                self.always_on_top = !self.always_on_top;
                let insert_after = if self.always_on_top {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                };
                unsafe {
                    let _ = SetWindowPos(
                        self.hwnd,
                        Some(insert_after),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                self.show_osd(if self.always_on_top {
                    "Siempre visible: Sí"
                } else {
                    "Siempre visible: No"
                });
            }
            PlayerAction::OpenFile => {
                return Some(DeferredOp::OpenFileDialog);
            }
            PlayerAction::Quit => {
                return Some(DeferredOp::Quit);
            }
        }
        None
    }

    fn cycle_speed(&mut self) {
        let cur = self.engine.playback_rate();
        let next = SPEED_PRESETS
            .iter()
            .copied()
            .find(|&p| p > cur + 0.01)
            .unwrap_or(SPEED_PRESETS[0]);
        if let Ok(r) = self.engine.set_playback_rate(next) {
            self.show_osd(format!("Velocidad {r:.2}x"));
        }
    }

    fn update_drawer_hover(&mut self, x: f32, y: f32) {
        let w = self.renderer.width as f32;
        let h = self.renderer.height as f32;
        let drawer = ControlBarLayout::drawer_rect(w, h);
        let in_drawer = self.drawer_open && renderer::point_in_rect(x, y, drawer);
        let in_left_edge = self.mouse_in_client && x >= 0.0 && x <= LEFT_TRIGGER_PX && y >= 0.0 && y <= h;

        if in_left_edge {
            self.drawer_open = true;
            self.drawer_leave_at = None;
        } else if self.drawer_open {
            if in_drawer {
                self.drawer_leave_at = None;
            } else if self.drawer_leave_at.is_none() {
                self.drawer_leave_at = Some(Instant::now());
            }
        }
    }

    fn update_cursor_visibility(&mut self, controls_visible: bool) {
        let should_hide = self.mouse_in_client
            && self.engine.has_video()
            && !self.engine.is_paused()
            && !controls_visible
            && !self.drawer_open;
        if should_hide != self.cursor_hidden {
            unsafe {
                ShowCursor(!should_hide);
            }
            self.cursor_hidden = should_hide;
        }
    }

    fn render_frame(&mut self, vsync: bool) {
        if let Some((pw, ph)) = self.pending_resize.take() {
            let _ = self.renderer.resize(pw, ph);
        }

        let now = Instant::now();
        if self.drawer_open {
            if let Some(left_at) = self.drawer_leave_at {
                if now.duration_since(left_at) >= DRAWER_HIDE_DELAY {
                    self.drawer_open = false;
                    self.drawer_leave_at = None;
                }
            }
        }

        let w = self.renderer.width as f32;
        let h = self.renderer.height as f32;
        let layout = ControlBarLayout::compute(w, h);
        let near_bar = self.mouse_in_client && self.mouse_pos.1 >= layout.bar.top - 16.0;
        let show_controls = !self.engine.has_source()
            || !self.engine.has_video()
            || self.engine.is_paused()
            || self.dragging_seek
            || self.dragging_volume
            || self.drawer_open
            || near_bar
            || now.duration_since(self.last_mouse_move) < Duration::from_millis(2200);

        self.update_cursor_visibility(show_controls);

        let hover_seek_ratio = if show_controls
            && self.mouse_in_client
            && self.engine.has_source()
            && renderer::point_in_rect(self.mouse_pos.0, self.mouse_pos.1, layout.seek_hit)
        {
            let span = (layout.seek_track.right - layout.seek_track.left).max(1.0);
            Some(((self.mouse_pos.0 - layout.seek_track.left) / span).clamp(0.0, 1.0))
        } else {
            None
        };

        let osd_alpha = if self.osd_text.is_some() {
            if now < self.osd_until {
                let rem = self.osd_until.duration_since(now).as_secs_f32();
                (rem / 0.25).clamp(0.0, 1.0)
            } else {
                self.osd_text = None;
                0.0
            }
        } else {
            0.0
        };

        let current_path_norm = self
            .playlist
            .current()
            .map(|p| p.to_string_lossy().to_ascii_lowercase());

        let history_items: Vec<HistoryItemView> = self
            .persisted
            .history
            .iter()
            .map(|entry| {
                let entry_norm = entry.path.to_string_lossy().to_ascii_lowercase();
                let is_current = current_path_norm
                    .as_ref()
                    .map(|c| c == &entry_norm)
                    .unwrap_or(false);
                let subtitle = entry
                    .path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("Archivo local")
                    .to_string();
                HistoryItemView {
                    title: entry.title.clone(),
                    subtitle,
                    is_current,
                }
            })
            .collect();

        let snap = UiSnapshot {
            title: self.playlist.current_title(),
            playlist_pos: self.playlist.position_label(),
            has_source: self.engine.has_source(),
            has_video: self.engine.has_video(),
            is_playing: self.engine.has_source() && !self.engine.is_paused(),
            current_time: self.engine.current_time(),
            duration: self.engine.duration(),
            volume: self.engine.volume(),
            muted: self.engine.is_muted(),
            compressor_enabled: self.engine.is_compressor_enabled(),
            speed: self.engine.playback_rate(),
            looping: self.engine.is_looping(),
            fullscreen: self.fullscreen,
            show_controls,
            hover_target: self.hover_target,
            hover_seek_ratio,
            drawer_open: self.drawer_open,
            drawer_scroll: self.drawer_scroll,
            history_items,
            osd_text: self.osd_text.clone(),
            osd_alpha,
        };

        let _ = self.renderer.render(&self.engine, &snap, vsync);
    }

    fn handle_seek_drag(&mut self, x: f32) {
        let layout = ControlBarLayout::compute(self.renderer.width as f32, self.renderer.height as f32);
        let span = (layout.seek_track.right - layout.seek_track.left).max(1.0);
        let ratio = ((x - layout.seek_track.left) / span).clamp(0.0, 1.0) as f64;
        let dur = self.engine.duration();
        if dur > 0.0 {
            let _ = self.engine.seek(dur * ratio);
        }
    }

    fn handle_volume_drag(&mut self, x: f32) {
        let layout = ControlBarLayout::compute(self.renderer.width as f32, self.renderer.height as f32);
        let span = (layout.vol_track.right - layout.vol_track.left).max(1.0);
        let ratio = ((x - layout.vol_track.left) / span).clamp(0.0, 1.0) as f64;
        if let Ok(v) = self.engine.set_volume(ratio) {
            if self.engine.is_muted() && v > 0.0 {
                let _ = self.engine.toggle_mute();
            }
            self.save_audio_prefs();
            self.show_osd(format!("Volumen {}%", (v * 100.0).round() as i32));
        }
    }
}

/// Runs deferred Win32 modal/window-style operations completely outside RefCell borrows
/// so re-entrant WM_SIZE / WM_TIMER / WM_PAINT messages can never trigger a BorrowMutError.
fn run_deferred_op(state: &RefCell<AppState>, hwnd: HWND, op: DeferredOp) {
    match op {
        DeferredOp::OpenFileDialog => {
            if let Some(path) = open_file_dialog_blocking(hwnd) {
                if let Ok(mut s) = state.try_borrow_mut() {
                    s.open_path(&path);
                    s.render_frame(false);
                }
            }
        }
        DeferredOp::ToggleFullscreen => {
            let (enable, saved_style, saved_placement, always_on_top) = {
                let Ok(mut s) = state.try_borrow_mut() else {
                    return;
                };
                let enable = !s.fullscreen;
                if enable {
                    unsafe {
                        s.saved_style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                        s.saved_placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
                        let _ = GetWindowPlacement(hwnd, &mut s.saved_placement);
                    }
                }
                s.fullscreen = enable;
                (enable, s.saved_style, s.saved_placement, s.always_on_top)
            };

            unsafe {
                if enable {
                    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                        let style = saved_style & !(WS_OVERLAPPEDWINDOW.0);
                        SetWindowLongW(hwnd, GWL_STYLE, style as i32);
                        let r = mi.rcMonitor;
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOP),
                            r.left,
                            r.top,
                            r.right - r.left,
                            r.bottom - r.top,
                            SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                        );
                    }
                } else {
                    SetWindowLongW(hwnd, GWL_STYLE, saved_style as i32);
                    let _ = SetWindowPlacement(hwnd, &saved_placement);
                    let insert_after = if always_on_top {
                        HWND_TOPMOST
                    } else {
                        HWND_NOTOPMOST
                    };
                    let _ = SetWindowPos(
                        hwnd,
                        Some(insert_after),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOZORDER
                            | SWP_NOOWNERZORDER
                            | SWP_FRAMECHANGED,
                    );
                }
            }

            if let Ok(mut s) = state.try_borrow_mut() {
                s.render_frame(false);
            }
        }
        DeferredOp::Quit => unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
    }
}

fn open_file_dialog_blocking(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        let Ok(dialog): windows::core::Result<IFileOpenDialog> =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
        else {
            return None;
        };
        let filters = [
            COMDLG_FILTERSPEC {
                pszName: w!("Archivos multimedia"),
                pszSpec: w!("*.mp4;*.m4v;*.mkv;*.webm;*.mov;*.avi;*.wmv;*.ts;*.m2ts;*.3gp;*.flv;*.mpg;*.mpeg;*.mp3;*.flac;*.wav;*.aac;*.m4a;*.ogg;*.opus;*.wma;*.alac"),
            },
            COMDLG_FILTERSPEC {
                pszName: w!("Todos los archivos"),
                pszSpec: w!("*.*"),
            },
        ];
        let _ = dialog.SetFileTypes(&filters);
        let _ = dialog.SetOptions(FOS_FILEMUSTEXIST);
        if dialog.Show(Some(hwnd)).is_ok() {
            if let Ok(item) = dialog.GetResult() {
                if let Ok(pwstr) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                    let result = pwstr.to_string().ok().map(PathBuf::from);
                    CoTaskMemFree(Some(pwstr.0 as *const _));
                    return result;
                }
            }
        }
        None
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;

        let instance = GetModuleHandleW(None)?;
        let class_name = w!("VeloxPlayerWndClass");
        let icon = LoadIconW(Some(instance.into()), windows::core::PCWSTR(1 as *const u16)).ok();

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            hIcon: icon.unwrap_or_default(),
            hIconSm: icon.unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name,
            w!("Velox Player"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1180,
            680,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        DragAcceptFiles(hwnd, true);

        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let renderer = Renderer::new(
            hwnd,
            (rect.right - rect.left).max(1) as u32,
            (rect.bottom - rect.top).max(1) as u32,
        )?;

        let persisted = PersistedState::load();
        let engine = MediaEngine::new(
            hwnd,
            &renderer.d3d_device,
            persisted.volume,
            persisted.muted,
            persisted.compressor_enabled,
        )?;

        let state = Rc::new(RefCell::new(AppState {
            hwnd,
            engine,
            renderer,
            playlist: Playlist::new(),
            persisted,
            always_on_top: false,
            fullscreen: false,
            saved_placement: WINDOWPLACEMENT::default(),
            saved_style: 0,
            last_mouse_move: Instant::now(),
            mouse_pos: (0.0, 0.0),
            mouse_in_client: false,
            tracking_leave: false,
            hover_target: HitTarget::None,
            dragging_seek: false,
            dragging_volume: false,
            drawer_open: false,
            drawer_leave_at: None,
            drawer_scroll: 0,
            osd_text: None,
            osd_until: Instant::now(),
            cursor_hidden: false,
            pending_resize: None,
        }));

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::into_raw(Rc::clone(&state)) as isize);

        if let Some(arg_path) = env::args_os().nth(1) {
            state.borrow_mut().open_path(&PathBuf::from(arg_path));
        }

        // 30 Hz UI/timer tick for audio stage, OSD fade, and 500ms drawer auto-hide
        let _ = SetTimer(Some(hwnd), TIMER_UI_TICK, 33, None);

        let mut msg = MSG::default();
        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    let raw = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    if raw != 0 {
                        drop(Rc::from_raw(raw as *const RefCell<AppState>));
                    }
                    CoUninitialize();
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let needs_vsync_loop = {
                let s = state.borrow();
                s.engine.has_video() && !s.engine.is_paused()
            };

            if needs_vsync_loop {
                state.borrow_mut().render_frame(true);
            } else {
                let _ = WaitMessage();
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<AppState>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &*ptr;

    match msg {
        WM_PAINT => {
            let _ = ValidateRect(Some(hwnd), None);
            if let Ok(mut s) = state.try_borrow_mut() {
                s.render_frame(false);
            }
            LRESULT(0)
        }
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as u32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            if w > 0 && h > 0 {
                if let Ok(mut s) = state.try_borrow_mut() {
                    let _ = s.renderer.resize(w, h);
                    s.pending_resize = None;
                    s.render_frame(false);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_UI_TICK {
                if let Ok(mut s) = state.try_borrow_mut() {
                    let drawer_waiting_hide = s.drawer_open && s.drawer_leave_at.is_some();
                    if !s.engine.has_video()
                        || s.engine.is_paused()
                        || s.osd_text.is_some()
                        || drawer_waiting_hide
                    {
                        s.render_frame(false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
            let alt = (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
            if let Some(action) = map_keydown(wparam.0 as u16, ctrl, shift, alt) {
                let deferred = if let Ok(mut s) = state.try_borrow_mut() {
                    let d = s.handle_action(action);
                    if d.is_none() {
                        s.render_frame(false);
                    }
                    d
                } else {
                    None
                };
                if let Some(op) = deferred {
                    run_deferred_op(state, hwnd, op);
                }
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut s) = state.try_borrow_mut() {
                s.mouse_pos = (x, y);
                s.mouse_in_client = true;
                s.last_mouse_move = Instant::now();

                if !s.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        s.tracking_leave = true;
                    }
                }

                s.update_drawer_hover(x, y);

                let layout =
                    ControlBarLayout::compute(s.renderer.width as f32, s.renderer.height as f32);
                s.hover_target = layout.hit_test(
                    x,
                    y,
                    s.renderer.width as f32,
                    s.renderer.height as f32,
                    s.drawer_open,
                    s.drawer_scroll,
                    s.persisted.history.len(),
                );

                if s.dragging_seek {
                    s.handle_seek_drag(x);
                } else if s.dragging_volume {
                    s.handle_volume_drag(x);
                }
                s.render_frame(false);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if let Ok(mut s) = state.try_borrow_mut() {
                s.tracking_leave = false;
                s.mouse_in_client = false;
                s.hover_target = HitTarget::None;
                if s.drawer_open && s.drawer_leave_at.is_none() {
                    s.drawer_leave_at = Some(Instant::now());
                }
                s.render_frame(false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let deferred = if let Ok(mut s) = state.try_borrow_mut() {
                s.mouse_pos = (x, y);
                s.mouse_in_client = true;
                s.last_mouse_move = Instant::now();
                let layout =
                    ControlBarLayout::compute(s.renderer.width as f32, s.renderer.height as f32);
                let hit = layout.hit_test(
                    x,
                    y,
                    s.renderer.width as f32,
                    s.renderer.height as f32,
                    s.drawer_open,
                    s.drawer_scroll,
                    s.persisted.history.len(),
                );
                let mut d = None;
                match hit {
                    HitTarget::SeekBar => {
                        s.dragging_seek = true;
                        let _ = SetCapture(hwnd);
                        s.handle_seek_drag(x);
                    }
                    HitTarget::VolumeSlider => {
                        s.dragging_volume = true;
                        let _ = SetCapture(hwnd);
                        s.handle_volume_drag(x);
                    }
                    HitTarget::HistoryBtn => {
                        s.drawer_open = !s.drawer_open;
                        s.drawer_leave_at = None;
                    }
                    HitTarget::PlayPause => d = s.handle_action(PlayerAction::TogglePlayPause),
                    HitTarget::PrevTrack => d = s.handle_action(PlayerAction::PrevTrack),
                    HitTarget::NextTrack => d = s.handle_action(PlayerAction::NextTrack),
                    HitTarget::Mute => d = s.handle_action(PlayerAction::ToggleMute),
                    HitTarget::Compressor => d = s.handle_action(PlayerAction::ToggleCompressor),
                    HitTarget::Speed => s.cycle_speed(),
                    HitTarget::Loop => d = s.handle_action(PlayerAction::ToggleLoop),
                    HitTarget::OpenFile => d = s.handle_action(PlayerAction::OpenFile),
                    HitTarget::Fullscreen => d = s.handle_action(PlayerAction::ToggleFullscreen),
                    HitTarget::DrawerArea => {}
                    HitTarget::DrawerItem(idx) => {
                        if let Some(entry) = s.persisted.history.get(idx).cloned() {
                            if entry.path.exists() {
                                s.open_path(&entry.path);
                                s.drawer_open = false;
                                s.drawer_leave_at = None;
                            } else {
                                s.show_osd("Archivo no encontrado");
                            }
                        }
                    }
                    HitTarget::None => {
                        if s.drawer_open {
                            s.drawer_open = false;
                            s.drawer_leave_at = None;
                        } else if !renderer::point_in_rect(x, y, layout.bar) {
                            d = s.handle_action(PlayerAction::TogglePlayPause);
                        }
                    }
                }
                if d.is_none() {
                    s.render_frame(false);
                }
                d
            } else {
                None
            };

            if let Some(op) = deferred {
                run_deferred_op(state, hwnd, op);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            if let Ok(mut s) = state.try_borrow_mut() {
                if s.dragging_seek || s.dragging_volume {
                    s.dragging_seek = false;
                    s.dragging_volume = false;
                    if msg == WM_LBUTTONUP {
                        let _ = ReleaseCapture();
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let should_fs = if let Ok(s) = state.try_borrow() {
                let layout =
                    ControlBarLayout::compute(s.renderer.width as f32, s.renderer.height as f32);
                let drawer =
                    ControlBarLayout::drawer_rect(s.renderer.width as f32, s.renderer.height as f32);
                let in_drawer = s.drawer_open && renderer::point_in_rect(x, y, drawer);
                y < layout.bar.top && !in_drawer
            } else {
                false
            };
            if should_fs {
                run_deferred_op(state, hwnd, DeferredOp::ToggleFullscreen);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            if let Ok(mut s) = state.try_borrow_mut() {
                let w = s.renderer.width as f32;
                let h = s.renderer.height as f32;
                let drawer = ControlBarLayout::drawer_rect(w, h);
                if s.drawer_open && renderer::point_in_rect(s.mouse_pos.0, s.mouse_pos.1, drawer) {
                    let max_rows = ControlBarLayout::drawer_max_rows(drawer);
                    let max_scroll = s.persisted.history.len().saturating_sub(max_rows);
                    if delta < 0 {
                        s.drawer_scroll = (s.drawer_scroll + 1).min(max_scroll);
                    } else {
                        s.drawer_scroll = s.drawer_scroll.saturating_sub(1);
                    }
                } else {
                    let step = if delta > 0 { 0.05 } else { -0.05 };
                    let _ = s.handle_action(PlayerAction::AdjustVolume(step));
                }
                s.render_frame(false);
            }
            LRESULT(0)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let mut buf = [0u16; 1024];
            let len = DragQueryFileW(hdrop, 0, Some(&mut buf[..]));
            DragFinish(hdrop);
            if len > 0 {
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                if let Ok(mut s) = state.try_borrow_mut() {
                    s.open_path(Path::new(&path));
                    s.render_frame(false);
                }
            }
            LRESULT(0)
        }
        WM_ENGINE_EVENT => {
            if let Ok(mut s) = state.try_borrow_mut() {
                match wparam.0 {
                    EVT_LOADED => {
                        s.engine.sync_saved_settings();
                        s.update_power_state();
                        s.render_frame(false);
                    }
                    EVT_ENDED => {
                        if !s.engine.is_looping()
                            && s.playlist.len() > 1
                            && s.playlist.next().is_some()
                        {
                            s.load_current_playlist_item();
                        }
                        s.update_power_state();
                        s.render_frame(false);
                    }
                    EVT_STATE_CHANGED => {
                        s.update_power_state();
                        s.render_frame(false);
                    }
                    EVT_ERROR => {
                        s.show_osd("Error de reproducción");
                        s.update_power_state();
                        s.render_frame(false);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Ok(mut s) = state.try_borrow_mut() {
                s.save_audio_prefs();
            }
            let _ = KillTimer(Some(hwnd), TIMER_UI_TICK);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
