use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows::core::{implement, Interface, Result, BSTR, HRESULT};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine,
    IMFMediaEngineClassFactory, IMFMediaEngineEx, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl,
    IMFTransform, MFARGB, MFCreateAttributes, MFCreateDXGIDeviceManager, MFSTARTUP_FULL,
    MFShutdown, MFStartup, MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER,
    MF_MEDIA_ENGINE_EVENT, MF_MEDIA_ENGINE_EVENT_CANPLAY, MF_MEDIA_ENGINE_EVENT_ENDED,
    MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA,
    MF_MEDIA_ENGINE_EVENT_PAUSE, MF_MEDIA_ENGINE_EVENT_PLAYING,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_ENGINE_EVENT: u32 = WM_APP + 1;

pub const EVT_LOADED: usize = 1;
pub const EVT_ENDED: usize = 2;
pub const EVT_ERROR: usize = 3;
pub const EVT_STATE_CHANGED: usize = 4;

extern "C" {
    fn VeloxCreateAgcMft(pp_out: *mut *mut c_void) -> HRESULT;
    fn VeloxAgcSetEnabled(ptr: *mut c_void, enabled: bool);
    fn VeloxAgcReset(ptr: *mut c_void);
}

#[implement(IMFMediaEngineNotify)]
struct EngineNotify {
    hwnd: HWND,
    ready: Arc<AtomicBool>,
}

impl IMFMediaEngineNotify_Impl for EngineNotify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, _param2: u32) -> Result<()> {
        let ev = MF_MEDIA_ENGINE_EVENT(event as i32);
        match ev {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA | MF_MEDIA_ENGINE_EVENT_CANPLAY => {
                self.ready.store(true, Ordering::Release);
                unsafe {
                    let _ = PostMessageW(
                        Some(self.hwnd),
                        WM_ENGINE_EVENT,
                        WPARAM(EVT_LOADED),
                        LPARAM(0),
                    );
                }
            }
            MF_MEDIA_ENGINE_EVENT_PLAYING | MF_MEDIA_ENGINE_EVENT_PAUSE => unsafe {
                let _ = PostMessageW(
                    Some(self.hwnd),
                    WM_ENGINE_EVENT,
                    WPARAM(EVT_STATE_CHANGED),
                    LPARAM(0),
                );
            },
            MF_MEDIA_ENGINE_EVENT_ENDED => unsafe {
                let _ = PostMessageW(
                    Some(self.hwnd),
                    WM_ENGINE_EVENT,
                    WPARAM(EVT_ENDED),
                    LPARAM(0),
                );
            },
            MF_MEDIA_ENGINE_EVENT_ERROR => unsafe {
                let _ = PostMessageW(
                    Some(self.hwnd),
                    WM_ENGINE_EVENT,
                    WPARAM(EVT_ERROR),
                    LPARAM(param1 as isize),
                );
            },
            _ => {}
        }
        Ok(())
    }
}

pub struct MediaEngine {
    engine: IMFMediaEngine,
    engine_ex: IMFMediaEngineEx,
    _dxgi_manager: IMFDXGIDeviceManager,
    agc_mft: Option<IMFTransform>,
    ready: Arc<AtomicBool>,
    has_source: bool,
    desired_volume: f64,
    desired_muted: bool,
    desired_rate: f64,
    desired_loop: bool,
    compressor_enabled: bool,
}

impl MediaEngine {
    pub fn new(
        hwnd: HWND,
        d3d_device: &ID3D11Device,
        initial_volume: f64,
        initial_muted: bool,
        initial_compressor: bool,
    ) -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;

            let mut reset_token: u32 = 0;
            let mut dxgi_manager: Option<IMFDXGIDeviceManager> = None;
            MFCreateDXGIDeviceManager(&mut reset_token, &mut dxgi_manager)?;
            let dxgi_manager = dxgi_manager.expect("IMFDXGIDeviceManager created");
            dxgi_manager.ResetDevice(d3d_device, reset_token)?;

            let ready = Arc::new(AtomicBool::new(false));
            let notify: IMFMediaEngineNotify = EngineNotify {
                hwnd,
                ready: Arc::clone(&ready),
            }
            .into();

            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 4)?;
            let attrs = attrs.expect("IMFAttributes created");
            attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &dxgi_manager)?;
            attrs.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;

            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine: IMFMediaEngine = factory.CreateInstance(0, Some(&attrs))?;
            let engine_ex: IMFMediaEngineEx = engine.cast()?;

            // Attach transparent broadband 0 dBFS AGC + peak limiter MFT
            let mut raw_mft: *mut c_void = std::ptr::null_mut();
            let agc_mft = if VeloxCreateAgcMft(&mut raw_mft).is_ok() && !raw_mft.is_null() {
                let mft = IMFTransform::from_raw(raw_mft);
                VeloxAgcSetEnabled(mft.as_raw(), initial_compressor);
                if let Ok(unk) = mft.cast::<windows::core::IUnknown>() {
                    let _ = engine_ex.InsertAudioEffect(&unk, true);
                }
                Some(mft)
            } else {
                None
            };

            let clamped_vol = initial_volume.clamp(0.0, 1.0);
            let _ = engine.SetVolume(clamped_vol);
            let _ = engine.SetMuted(initial_muted);

            Ok(Self {
                engine,
                engine_ex,
                _dxgi_manager: dxgi_manager,
                agc_mft,
                ready,
                has_source: false,
                desired_volume: clamped_vol,
                desired_muted: initial_muted,
                desired_rate: 1.0,
                desired_loop: false,
                compressor_enabled: initial_compressor,
            })
        }
    }

    pub fn load_file(&mut self, path: &Path) -> Result<()> {
        self.ready.store(false, Ordering::Release);
        if let Some(mft) = &self.agc_mft {
            unsafe { VeloxAgcReset(mft.as_raw()) };
        }
        let raw = path.to_string_lossy();
        let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        let bstr = BSTR::from(clean);
        unsafe {
            let _ = self.engine.SetDefaultPlaybackRate(self.desired_rate);
            self.engine.SetSource(&bstr)?;
            self.engine.Load()?;
            self.sync_saved_settings();
            self.engine.Play()?;
        }
        self.has_source = true;
        Ok(())
    }

    pub fn sync_saved_settings(&self) {
        unsafe {
            let _ = self.engine.SetVolume(self.desired_volume);
            let _ = self.engine.SetMuted(self.desired_muted);
            let _ = self.engine.SetPlaybackRate(self.desired_rate);
            let _ = self.engine.SetLoop(self.desired_loop);
        }
    }

    pub fn has_source(&self) -> bool {
        self.has_source
    }

    #[allow(dead_code)]
    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub fn play(&self) -> Result<()> {
        unsafe { self.engine.Play() }
    }

    pub fn pause(&self) -> Result<()> {
        unsafe { self.engine.Pause() }
    }

    pub fn is_paused(&self) -> bool {
        unsafe { self.engine.IsPaused().as_bool() }
    }

    pub fn toggle_play_pause(&self) -> Result<bool> {
        if self.is_paused() {
            self.play()?;
            Ok(true)
        } else {
            self.pause()?;
            Ok(false)
        }
    }

    pub fn duration(&self) -> f64 {
        if !self.has_source {
            return 0.0;
        }
        let d = unsafe { self.engine.GetDuration() };
        if d.is_finite() && d > 0.0 {
            d
        } else {
            0.0
        }
    }

    pub fn current_time(&self) -> f64 {
        if !self.has_source {
            return 0.0;
        }
        let t = unsafe { self.engine.GetCurrentTime() };
        if t.is_finite() && t >= 0.0 {
            t
        } else {
            0.0
        }
    }

    pub fn seek(&self, seconds: f64) -> Result<()> {
        if !self.has_source {
            return Ok(());
        }
        let dur = self.duration();
        let clamped = if dur > 0.0 {
            seconds.clamp(0.0, dur)
        } else {
            seconds.max(0.0)
        };
        unsafe { self.engine.SetCurrentTime(clamped) }
    }

    pub fn seek_relative(&self, delta: f64) -> Result<f64> {
        let target = (self.current_time() + delta).max(0.0);
        self.seek(target)?;
        Ok(self.current_time())
    }

    pub fn volume(&self) -> f64 {
        self.desired_volume
    }

    pub fn set_volume(&mut self, volume: f64) -> Result<f64> {
        let v = volume.clamp(0.0, 1.0);
        self.desired_volume = v;
        unsafe { self.engine.SetVolume(v)? };
        Ok(v)
    }

    pub fn is_muted(&self) -> bool {
        self.desired_muted
    }

    pub fn toggle_mute(&mut self) -> Result<bool> {
        let next = !self.desired_muted;
        self.desired_muted = next;
        unsafe { self.engine.SetMuted(next)? };
        Ok(next)
    }

    pub fn is_compressor_enabled(&self) -> bool {
        self.compressor_enabled
    }

    pub fn toggle_compressor(&mut self) -> bool {
        self.compressor_enabled = !self.compressor_enabled;
        if let Some(mft) = &self.agc_mft {
            unsafe { VeloxAgcSetEnabled(mft.as_raw(), self.compressor_enabled) };
        }
        self.compressor_enabled
    }

    pub fn playback_rate(&self) -> f64 {
        self.desired_rate
    }

    pub fn set_playback_rate(&mut self, rate: f64) -> Result<f64> {
        let clamped = rate.clamp(0.25, 4.0);
        self.desired_rate = clamped;
        unsafe { self.engine.SetPlaybackRate(clamped)? };
        Ok(clamped)
    }

    pub fn is_looping(&self) -> bool {
        self.desired_loop
    }

    pub fn toggle_loop(&mut self) -> Result<bool> {
        let next = !self.desired_loop;
        self.desired_loop = next;
        unsafe { self.engine.SetLoop(next)? };
        Ok(next)
    }

    pub fn frame_step(&self, forward: bool) -> Result<()> {
        if !self.has_video() {
            return Ok(());
        }
        unsafe { self.engine_ex.FrameStep(forward) }
    }

    pub fn has_video(&self) -> bool {
        self.has_source && unsafe { self.engine.HasVideo().as_bool() }
    }

    pub fn video_size(&self) -> Option<(u32, u32)> {
        if !self.has_video() {
            return None;
        }
        let mut w = 0u32;
        let mut h = 0u32;
        let res = unsafe {
            self.engine
                .GetNativeVideoSize(Some(&mut w as *mut u32), Some(&mut h as *mut u32))
        };
        if res.is_ok() && w > 0 && h > 0 {
            Some((w, h))
        } else {
            None
        }
    }

    /// Queries Media Engine for a frame tick and transfers the decoded GPU
    /// surface directly to the DXGI backbuffer.
    pub fn render_video_frame(&self, backbuffer: &ID3D11Texture2D, dest_rect: RECT) -> bool {
        if !self.has_video() {
            return false;
        }
        unsafe {
            let tick = self.engine.OnVideoStreamTick();
            let border = MFARGB {
                rgbBlue: 11,
                rgbGreen: 15,
                rgbRed: 23,
                rgbAlpha: 255,
            };
            let _ = self.engine.TransferVideoFrame(
                backbuffer,
                None,
                &dest_rect,
                Some(&border as *const MFARGB),
            );
            tick.is_ok()
        }
    }
}

impl Drop for MediaEngine {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine_ex.RemoveAllEffects();
            let _ = self.engine.Shutdown();
            let _ = MFShutdown();
        }
    }
}
