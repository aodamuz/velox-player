use std::mem::ManuallyDrop;

use windows::core::{w, Interface, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory,
    ID2D1Factory1, ID2D1PathGeometry, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_DASH_STYLE_SOLID, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread,
    ID3D11RenderTargetView, ID3D11Texture2D, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
    DXGI_MWA_NO_ALT_ENTER, DXGI_PRESENT, DXGI_SCALING_NONE, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

use crate::engine::MediaEngine;
use crate::shortcuts::format_duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    None,
    SeekBar,
    HistoryBtn,
    PlayPause,
    PrevTrack,
    NextTrack,
    Mute,
    VolumeSlider,
    Compressor,
    Speed,
    Loop,
    OpenFile,
    Fullscreen,
    DrawerArea,
    DrawerItem(usize),
}

pub struct HistoryItemView {
    pub title: String,
    pub subtitle: String,
    pub is_current: bool,
}

pub struct UiSnapshot {
    pub title: String,
    pub playlist_pos: String,
    pub has_source: bool,
    pub has_video: bool,
    pub is_playing: bool,
    pub current_time: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub compressor_enabled: bool,
    pub speed: f64,
    pub looping: bool,
    pub fullscreen: bool,
    pub show_controls: bool,
    pub hover_target: HitTarget,
    pub hover_seek_ratio: Option<f32>,
    pub drawer_open: bool,
    pub drawer_scroll: usize,
    pub history_items: Vec<HistoryItemView>,
    pub osd_text: Option<String>,
    pub osd_alpha: f32,
}

#[derive(Clone, Copy)]
pub struct ControlBarLayout {
    pub bar: D2D_RECT_F,
    pub seek_hit: D2D_RECT_F,
    pub seek_track: D2D_RECT_F,
    pub btn_history: D2D_RECT_F,
    pub btn_prev: D2D_RECT_F,
    pub btn_play: D2D_RECT_F,
    pub btn_next: D2D_RECT_F,
    pub btn_mute: D2D_RECT_F,
    pub vol_hit: D2D_RECT_F,
    pub vol_track: D2D_RECT_F,
    pub btn_compressor: D2D_RECT_F,
    pub btn_speed: D2D_RECT_F,
    pub btn_loop: D2D_RECT_F,
    pub btn_open: D2D_RECT_F,
    pub btn_fullscreen: D2D_RECT_F,
}

impl ControlBarLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let margin_x = 18.0_f32;
        let bar_w = (width - margin_x * 2.0).max(460.0).min(width.max(320.0));
        let bar_h = 74.0_f32;
        let left = (width - bar_w) * 0.5;
        let top = (height - bar_h - 16.0).max(0.0);
        let right = left + bar_w;
        let bottom = top + bar_h;

        let seek_track = D2D_RECT_F {
            left: left + 16.0,
            top: top + 14.0,
            right: right - 16.0,
            bottom: top + 18.0,
        };
        let seek_hit = D2D_RECT_F {
            left: seek_track.left - 4.0,
            top: top + 4.0,
            right: seek_track.right + 4.0,
            bottom: top + 28.0,
        };

        let row_top = top + 31.0;
        let row_bottom = row_top + 34.0;

        let btn_history = D2D_RECT_F {
            left: left + 12.0,
            top: row_top,
            right: left + 44.0,
            bottom: row_bottom,
        };
        let btn_prev = D2D_RECT_F {
            left: btn_history.right + 4.0,
            top: row_top,
            right: btn_history.right + 36.0,
            bottom: row_bottom,
        };
        let btn_play = D2D_RECT_F {
            left: btn_prev.right + 4.0,
            top: row_top,
            right: btn_prev.right + 40.0,
            bottom: row_bottom,
        };
        let btn_next = D2D_RECT_F {
            left: btn_play.right + 4.0,
            top: row_top,
            right: btn_play.right + 36.0,
            bottom: row_bottom,
        };

        // Right-aligned cluster with generous single-line button bounds
        let btn_fullscreen = D2D_RECT_F {
            left: right - 46.0,
            top: row_top,
            right: right - 12.0,
            bottom: row_bottom,
        };
        let btn_open = D2D_RECT_F {
            left: btn_fullscreen.left - 38.0,
            top: row_top,
            right: btn_fullscreen.left - 4.0,
            bottom: row_bottom,
        };
        let btn_loop = D2D_RECT_F {
            left: btn_open.left - 38.0,
            top: row_top,
            right: btn_open.left - 4.0,
            bottom: row_bottom,
        };
        let btn_speed = D2D_RECT_F {
            left: btn_loop.left - 50.0,
            top: row_top,
            right: btn_loop.left - 4.0,
            bottom: row_bottom,
        };
        let btn_compressor = D2D_RECT_F {
            left: btn_speed.left - 38.0,
            top: row_top,
            right: btn_speed.left - 4.0,
            bottom: row_bottom,
        };

        let vol_track = D2D_RECT_F {
            left: btn_compressor.left - 88.0,
            top: row_top + 15.0,
            right: btn_compressor.left - 12.0,
            bottom: row_top + 19.0,
        };
        let vol_hit = D2D_RECT_F {
            left: vol_track.left - 6.0,
            top: row_top,
            right: vol_track.right + 6.0,
            bottom: row_bottom,
        };
        let btn_mute = D2D_RECT_F {
            left: vol_hit.left - 36.0,
            top: row_top,
            right: vol_hit.left - 2.0,
            bottom: row_bottom,
        };

        Self {
            bar: D2D_RECT_F {
                left,
                top,
                right,
                bottom,
            },
            seek_hit,
            seek_track,
            btn_history,
            btn_prev,
            btn_play,
            btn_next,
            btn_mute,
            vol_hit,
            vol_track,
            btn_compressor,
            btn_speed,
            btn_loop,
            btn_open,
            btn_fullscreen,
        }
    }

    pub fn drawer_rect(width: f32, height: f32) -> D2D_RECT_F {
        let bar = Self::compute(width, height).bar;
        let max_w = (width - 28.0).max(220.0);
        let drawer_w = 310.0_f32.min(max_w);
        D2D_RECT_F {
            left: 14.0,
            top: 14.0,
            right: 14.0 + drawer_w,
            bottom: (bar.top - 12.0).max(160.0),
        }
    }

    pub fn drawer_row_rect(drawer: D2D_RECT_F, visible_index: usize) -> D2D_RECT_F {
        let start_y = drawer.top + 48.0;
        let row_h = 44.0_f32;
        let top = start_y + (visible_index as f32) * row_h;
        D2D_RECT_F {
            left: drawer.left + 10.0,
            top,
            right: drawer.right - 10.0,
            bottom: top + row_h - 4.0,
        }
    }

    pub fn drawer_max_rows(drawer: D2D_RECT_F) -> usize {
        let avail = (drawer.bottom - (drawer.top + 56.0)).max(0.0);
        (avail / 44.0).floor() as usize
    }

    pub fn hit_test(
        &self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        drawer_open: bool,
        drawer_scroll: usize,
        history_count: usize,
    ) -> HitTarget {
        if drawer_open {
            let drawer = Self::drawer_rect(width, height);
            if point_in_rect(x, y, drawer) {
                let max_rows = Self::drawer_max_rows(drawer);
                let visible = history_count.saturating_sub(drawer_scroll).min(max_rows);
                for idx in 0..visible {
                    let row = Self::drawer_row_rect(drawer, idx);
                    if point_in_rect(x, y, row) {
                        return HitTarget::DrawerItem(drawer_scroll + idx);
                    }
                }
                return HitTarget::DrawerArea;
            }
        }

        if point_in_rect(x, y, self.seek_hit) {
            HitTarget::SeekBar
        } else if point_in_rect(x, y, self.btn_history) {
            HitTarget::HistoryBtn
        } else if point_in_rect(x, y, self.btn_play) {
            HitTarget::PlayPause
        } else if point_in_rect(x, y, self.btn_prev) {
            HitTarget::PrevTrack
        } else if point_in_rect(x, y, self.btn_next) {
            HitTarget::NextTrack
        } else if point_in_rect(x, y, self.btn_mute) {
            HitTarget::Mute
        } else if point_in_rect(x, y, self.vol_hit) {
            HitTarget::VolumeSlider
        } else if point_in_rect(x, y, self.btn_compressor) {
            HitTarget::Compressor
        } else if point_in_rect(x, y, self.btn_speed) {
            HitTarget::Speed
        } else if point_in_rect(x, y, self.btn_loop) {
            HitTarget::Loop
        } else if point_in_rect(x, y, self.btn_open) {
            HitTarget::OpenFile
        } else if point_in_rect(x, y, self.btn_fullscreen) {
            HitTarget::Fullscreen
        } else {
            HitTarget::None
        }
    }

    pub fn rect_for_target(&self, target: HitTarget) -> Option<D2D_RECT_F> {
        match target {
            HitTarget::HistoryBtn => Some(self.btn_history),
            HitTarget::PrevTrack => Some(self.btn_prev),
            HitTarget::PlayPause => Some(self.btn_play),
            HitTarget::NextTrack => Some(self.btn_next),
            HitTarget::Mute => Some(self.btn_mute),
            HitTarget::Compressor => Some(self.btn_compressor),
            HitTarget::Speed => Some(self.btn_speed),
            HitTarget::Loop => Some(self.btn_loop),
            HitTarget::OpenFile => Some(self.btn_open),
            HitTarget::Fullscreen => Some(self.btn_fullscreen),
            _ => None,
        }
    }
}

pub fn point_in_rect(x: f32, y: f32, r: D2D_RECT_F) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

struct VectorIcons {
    play: ID2D1PathGeometry,
    prev: ID2D1PathGeometry,
    next: ID2D1PathGeometry,
    speaker: ID2D1PathGeometry,
    wave_1: ID2D1PathGeometry,
    wave_2: ID2D1PathGeometry,
    repeat: ID2D1PathGeometry,
    repeat_heads: ID2D1PathGeometry,
    folder_open: ID2D1PathGeometry,
    maximize: ID2D1PathGeometry,
    minimize: ID2D1PathGeometry,
    history_clock: ID2D1PathGeometry,
}

pub struct Renderer {
    pub d3d_device: ID3D11Device,
    d3d_context: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain1,
    rtv: Option<ID3D11RenderTargetView>,
    backbuffer: Option<ID3D11Texture2D>,
    d2d_context: ID2D1DeviceContext,
    d2d_target: Option<ID2D1Bitmap1>,
    brush: ID2D1SolidColorBrush,
    stroke_round: ID2D1StrokeStyle,
    icons: VectorIcons,
    fmt_title: IDWriteTextFormat,
    fmt_ui: IDWriteTextFormat,
    fmt_ui_muted: IDWriteTextFormat,
    fmt_ui_right: IDWriteTextFormat,
    fmt_mono: IDWriteTextFormat,
    fmt_center: IDWriteTextFormat,
    fmt_small: IDWriteTextFormat,
    pub width: u32,
    pub height: u32,
}

impl Renderer {
    pub fn new(hwnd: HWND, width: u32, height: u32) -> Result<Self> {
        unsafe {
            let mut d3d_device: Option<ID3D11Device> = None;
            let mut d3d_context: Option<ID3D11DeviceContext> = None;
            let feature_levels = [D3D_FEATURE_LEVEL_11_0];

            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device as *mut _),
                None,
                Some(&mut d3d_context as *mut _),
            )?;

            let d3d_device = d3d_device.expect("ID3D11Device");
            let d3d_context = d3d_context.expect("ID3D11DeviceContext");

            let multithread: ID3D11Multithread = d3d_device.cast()?;
            let _ = multithread.SetMultithreadProtected(true);

            let dxgi_factory: IDXGIFactory2 = CreateDXGIFactory1()?;
            let _ = dxgi_factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);

            let w = width.max(1);
            let h = height.max(1);
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_NONE,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                Flags: 0,
            };

            let swap_chain = dxgi_factory.CreateSwapChainForHwnd(&d3d_device, hwnd, &desc, None, None)?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let base_factory: ID2D1Factory = d2d_factory.cast()?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            };
            let stroke_round = base_factory.CreateStrokeStyle(&stroke_props, None)?;
            let icons = build_vector_icons(&base_factory)?;

            let dxgi_device: IDXGIDevice = d3d_device.cast()?;
            let d2d_device: ID2D1Device = d2d_factory.CreateDevice(&dxgi_device)?;
            let d2d_context = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;

            let brush = d2d_context.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 1.0), None)?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };

            let fmt_title = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                20.0,
                w!("en-US"),
            )?;
            fmt_title.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            fmt_title.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt_title.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ell_title = dwrite.CreateEllipsisTrimmingSign(&fmt_title)?;
            fmt_title.SetTrimming(&trimming, Some(&ell_title))?;

            let fmt_ui = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                13.0,
                w!("en-US"),
            )?;
            fmt_ui.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            fmt_ui.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt_ui.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ell_ui = dwrite.CreateEllipsisTrimmingSign(&fmt_ui)?;
            fmt_ui.SetTrimming(&trimming, Some(&ell_ui))?;

            let fmt_ui_muted = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                w!("en-US"),
            )?;
            fmt_ui_muted.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            fmt_ui_muted.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt_ui_muted.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ell_muted = dwrite.CreateEllipsisTrimmingSign(&fmt_ui_muted)?;
            fmt_ui_muted.SetTrimming(&trimming, Some(&ell_muted))?;

            let fmt_ui_right = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.5,
                w!("en-US"),
            )?;
            fmt_ui_right.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
            fmt_ui_right.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt_ui_right.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;

            let fmt_mono = dwrite.CreateTextFormat(
                w!("Consolas"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.5,
                w!("en-US"),
            )?;
            fmt_mono.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            fmt_mono.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt_mono.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;

            let fmt_center = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.5,
                w!("en-US"),
            )?;
            fmt_center.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            fmt_center.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt_center.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;

            let fmt_small = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.5,
                w!("en-US"),
            )?;
            fmt_small.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            fmt_small.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt_small.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;

            let mut renderer = Self {
                d3d_device,
                d3d_context,
                swap_chain,
                rtv: None,
                backbuffer: None,
                d2d_context,
                d2d_target: None,
                brush,
                stroke_round,
                icons,
                fmt_title,
                fmt_ui,
                fmt_ui_muted,
                fmt_ui_right,
                fmt_mono,
                fmt_center,
                fmt_small,
                width: w,
                height: h,
            };
            renderer.rebuild_targets()?;
            Ok(renderer)
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return Ok(());
        }
        self.width = w;
        self.height = h;

        unsafe {
            self.d2d_context.SetTarget(None);
            self.d2d_target = None;
            self.rtv = None;
            self.backbuffer = None;
            self.d3d_context.Flush();
            self.swap_chain.ResizeBuffers(
                0,
                w,
                h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG(0),
            )?;
        }
        self.rebuild_targets()
    }

    fn rebuild_targets(&mut self) -> Result<()> {
        unsafe {
            let backbuffer: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
            let mut rtv: Option<ID3D11RenderTargetView> = None;
            self.d3d_device
                .CreateRenderTargetView(&backbuffer, None, Some(&mut rtv as *mut _))?;

            let surface: IDXGISurface = backbuffer.cast()?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: ManuallyDrop::new(None),
            };
            let d2d_target = self
                .d2d_context
                .CreateBitmapFromDxgiSurface(&surface, Some(&props as *const _))?;

            self.backbuffer = Some(backbuffer);
            self.rtv = rtv;
            self.d2d_target = Some(d2d_target);
        }
        Ok(())
    }

    pub fn render(&self, engine: &MediaEngine, ui: &UiSnapshot, vsync: bool) -> Result<()> {
        unsafe {
            if let Some(rtv) = &self.rtv {
                let clear = [11.0 / 255.0, 15.0 / 255.0, 23.0 / 255.0, 1.0];
                self.d3d_context.ClearRenderTargetView(rtv, &clear);
            }

            if ui.has_video {
                if let Some(backbuffer) = &self.backbuffer {
                    let dest = compute_video_rect(self.width, self.height, engine.video_size());
                    engine.render_video_frame(backbuffer, dest);
                }
            }

            if let Some(target) = &self.d2d_target {
                self.d2d_context.SetTarget(target);
                self.d2d_context.BeginDraw();
                self.d2d_context.SetTransform(&matrix_identity());

                let w = self.width as f32;
                let h = self.height as f32;

                if !ui.has_source {
                    self.draw_empty_state(w, h);
                } else if !ui.has_video {
                    self.draw_audio_stage(w, h, ui);
                }

                if ui.drawer_open {
                    self.draw_history_drawer(w, h, ui);
                } else if ui.show_controls || !ui.has_source || !ui.has_video {
                    self.draw_left_edge_hint(h);
                }

                if ui.show_controls || !ui.has_source || !ui.has_video || ui.drawer_open {
                    let layout = ControlBarLayout::compute(w, h);
                    self.draw_control_bar(&layout, ui);
                }

                if let Some(osd) = &ui.osd_text {
                    if ui.osd_alpha > 0.02 {
                        self.draw_osd(w, osd, ui.osd_alpha);
                    }
                }

                self.d2d_context.SetTransform(&matrix_identity());
                let _ = self.d2d_context.EndDraw(None, None);
                self.d2d_context.SetTarget(None);
            }

            let sync_interval = if vsync { 1 } else { 0 };
            let _ = self.swap_chain.Present(sync_interval, DXGI_PRESENT(0));
        }
        Ok(())
    }

    unsafe fn draw_empty_state(&self, w: f32, h: f32) {
        let cx = w * 0.5;
        let cy = (h - 70.0) * 0.5;

        self.brush.SetColor(&color(0.08, 0.11, 0.17, 1.0));
        let box_rect = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: cx - 250.0,
                top: cy - 86.0,
                right: cx + 250.0,
                bottom: cy + 86.0,
            },
            radiusX: 14.0,
            radiusY: 14.0,
        };
        self.d2d_context.FillRoundedRectangle(&box_rect, &self.brush);

        self.brush.SetColor(&color(0.18, 0.24, 0.34, 1.0));
        self.d2d_context
            .DrawRoundedRectangle(&box_rect, &self.brush, 1.0, None);

        self.brush.SetColor(&color(0.95, 0.97, 1.0, 1.0));
        let title_w: Vec<u16> = "Velox Player\0".encode_utf16().collect();
        self.d2d_context.DrawText(
            &title_w[..title_w.len() - 1],
            &self.fmt_title,
            &D2D_RECT_F {
                left: cx - 220.0,
                top: cy - 54.0,
                right: cx + 220.0,
                bottom: cy - 18.0,
            },
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );

        self.brush.SetColor(&color(0.62, 0.69, 0.79, 1.0));
        let sub_w: Vec<u16> =
            "Arrastra un video o audio aquí, o presiona O para abrir\0"
                .encode_utf16()
                .collect();
        self.d2d_context.DrawText(
            &sub_w[..sub_w.len() - 1],
            &self.fmt_center,
            &D2D_RECT_F {
                left: cx - 230.0,
                top: cy - 8.0,
                right: cx + 230.0,
                bottom: cy + 20.0,
            },
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );

        self.brush.SetColor(&color(0.22, 0.74, 0.97, 0.92));
        let keys_w: Vec<u16> =
            "Space Pausa  ·  Flechas ±5s (Ctrl ±10s · Ctrl+Shift ±60s)  ·  Borde izq: Historial\0"
                .encode_utf16()
                .collect();
        self.d2d_context.DrawText(
            &keys_w[..keys_w.len() - 1],
            &self.fmt_small,
            &D2D_RECT_F {
                left: cx - 240.0,
                top: cy + 28.0,
                right: cx + 240.0,
                bottom: cy + 56.0,
            },
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    unsafe fn draw_audio_stage(&self, w: f32, h: f32, ui: &UiSnapshot) {
        let cx = w * 0.5;
        let cy = (h - 90.0) * 0.5;

        self.brush.SetColor(&color(0.11, 0.15, 0.23, 1.0));
        self.d2d_context.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy - 28.0 },
                radiusX: 54.0,
                radiusY: 54.0,
            },
            &self.brush,
        );
        self.brush.SetColor(&color(0.22, 0.74, 0.97, 0.85));
        self.d2d_context.DrawEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy - 28.0 },
                radiusX: 54.0,
                radiusY: 54.0,
            },
            &self.brush,
            1.5,
            None,
        );

        let bar_count = 9;
        let bar_w = 4.0_f32;
        let gap = 5.0_f32;
        let start_x = cx - ((bar_count as f32) * bar_w + ((bar_count - 1) as f32) * gap) * 0.5;
        for i in 0..bar_count {
            let phase = ui.current_time * 7.5 + (i as f64) * 0.85;
            let amp = if ui.is_playing {
                0.35 + 0.65 * ((phase.sin() * 0.5 + 0.5) as f32)
            } else {
                0.22
            };
            let bh = 8.0 + 30.0 * amp;
            let x = start_x + (i as f32) * (bar_w + gap);
            self.brush.SetColor(&color(0.22, 0.74, 0.97, 0.95));
            self.d2d_context.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: x,
                        top: cy - 28.0 - bh * 0.5,
                        right: x + bar_w,
                        bottom: cy - 28.0 + bh * 0.5,
                    },
                    radiusX: 2.0,
                    radiusY: 2.0,
                },
                &self.brush,
            );
        }

        self.brush.SetColor(&color(0.96, 0.97, 0.99, 1.0));
        let title_w: Vec<u16> = format!("{}\0", ui.title).encode_utf16().collect();
        self.d2d_context.DrawText(
            &title_w[..title_w.len() - 1],
            &self.fmt_title,
            &D2D_RECT_F {
                left: 64.0,
                top: cy + 44.0,
                right: w - 64.0,
                bottom: cy + 78.0,
            },
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );

        let meta = if ui.playlist_pos.is_empty() {
            "Audio".to_string()
        } else {
            format!("Pista {}", ui.playlist_pos)
        };
        self.brush.SetColor(&color(0.58, 0.65, 0.75, 1.0));
        let meta_w: Vec<u16> = format!("{meta}\0").encode_utf16().collect();
        self.d2d_context.DrawText(
            &meta_w[..meta_w.len() - 1],
            &self.fmt_center,
            &D2D_RECT_F {
                left: 64.0,
                top: cy + 80.0,
                right: w - 64.0,
                bottom: cy + 104.0,
            },
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    unsafe fn draw_left_edge_hint(&self, h: f32) {
        let cy = (h - 74.0) * 0.5;
        self.brush.SetColor(&color(0.22, 0.74, 0.97, 0.45));
        self.d2d_context.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 3.0,
                    top: (cy - 28.0).max(16.0),
                    right: 7.0,
                    bottom: (cy + 28.0).max(72.0),
                },
                radiusX: 2.0,
                radiusY: 2.0,
            },
            &self.brush,
        );
    }

    unsafe fn draw_history_drawer(&self, w: f32, h: f32, ui: &UiSnapshot) {
        let drawer = ControlBarLayout::drawer_rect(w, h);
        self.brush.SetColor(&color(0.05, 0.08, 0.13, 0.93));
        let bg = D2D1_ROUNDED_RECT {
            rect: drawer,
            radiusX: 12.0,
            radiusY: 12.0,
        };
        self.d2d_context.FillRoundedRectangle(&bg, &self.brush);

        self.brush.SetColor(&color(0.22, 0.28, 0.38, 0.9));
        self.d2d_context
            .DrawRoundedRectangle(&bg, &self.brush, 1.0, None);

        // Header
        self.brush.SetColor(&color(0.95, 0.97, 1.0, 1.0));
        let hdr_w: Vec<u16> = "Historial reciente\0".encode_utf16().collect();
        self.d2d_context.DrawText(
            &hdr_w[..hdr_w.len() - 1],
            &self.fmt_ui,
            &D2D_RECT_F {
                left: drawer.left + 14.0,
                top: drawer.top + 12.0,
                right: drawer.right - 72.0,
                bottom: drawer.top + 36.0,
            },
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );

        let count_str = format!("{} archivos\0", ui.history_items.len());
        let count_w: Vec<u16> = count_str.encode_utf16().collect();
        self.brush.SetColor(&color(0.56, 0.64, 0.76, 1.0));
        self.d2d_context.DrawText(
            &count_w[..count_w.len() - 1],
            &self.fmt_ui_right,
            &D2D_RECT_F {
                left: drawer.right - 100.0,
                top: drawer.top + 12.0,
                right: drawer.right - 14.0,
                bottom: drawer.top + 36.0,
            },
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );

        // Divider line
        self.brush.SetColor(&color(0.18, 0.24, 0.34, 0.7));
        self.d2d_context.DrawLine(
            D2D_POINT_2F {
                x: drawer.left + 10.0,
                y: drawer.top + 42.0,
            },
            D2D_POINT_2F {
                x: drawer.right - 10.0,
                y: drawer.top + 42.0,
            },
            &self.brush,
            1.0,
            None,
        );

        if ui.history_items.is_empty() {
            self.brush.SetColor(&color(0.56, 0.64, 0.76, 1.0));
            let empty_w: Vec<u16> =
                "Aún no has reproducido archivos\0".encode_utf16().collect();
            self.d2d_context.DrawText(
                &empty_w[..empty_w.len() - 1],
                &self.fmt_center,
                &D2D_RECT_F {
                    left: drawer.left + 14.0,
                    top: drawer.top + 70.0,
                    right: drawer.right - 14.0,
                    bottom: drawer.top + 104.0,
                },
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            return;
        }

        let max_rows = ControlBarLayout::drawer_max_rows(drawer);
        let start = ui.drawer_scroll.min(ui.history_items.len());
        let end = (start + max_rows).min(ui.history_items.len());

        for (vis_idx, item_idx) in (start..end).enumerate() {
            let item = &ui.history_items[item_idx];
            let row = ControlBarLayout::drawer_row_rect(drawer, vis_idx);
            let hovered = ui.hover_target == HitTarget::DrawerItem(item_idx);

            if item.is_current {
                self.brush.SetColor(&color(0.22, 0.74, 0.97, 0.18));
                self.d2d_context.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: row,
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &self.brush,
                );
            } else if hovered {
                self.brush.SetColor(&color(1.0, 1.0, 1.0, 0.08));
                self.d2d_context.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: row,
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &self.brush,
                );
            }

            if item.is_current {
                self.brush.SetColor(&color(0.22, 0.74, 0.97, 1.0));
            } else {
                self.brush.SetColor(&color(0.92, 0.95, 0.99, 1.0));
            }
            let title_w: Vec<u16> = format!("{}\0", item.title).encode_utf16().collect();
            self.d2d_context.DrawText(
                &title_w[..title_w.len() - 1],
                &self.fmt_ui,
                &D2D_RECT_F {
                    left: row.left + 10.0,
                    top: row.top + 3.0,
                    right: row.right - 10.0,
                    bottom: row.top + 22.0,
                },
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );

            self.brush.SetColor(&color(0.55, 0.62, 0.74, 1.0));
            let sub_w: Vec<u16> = format!("{}\0", item.subtitle).encode_utf16().collect();
            self.d2d_context.DrawText(
                &sub_w[..sub_w.len() - 1],
                &self.fmt_ui_muted,
                &D2D_RECT_F {
                    left: row.left + 10.0,
                    top: row.top + 21.0,
                    right: row.right - 10.0,
                    bottom: row.bottom - 2.0,
                },
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    unsafe fn draw_control_bar(&self, l: &ControlBarLayout, ui: &UiSnapshot) {
        // Translucent dark glass panel
        self.brush.SetColor(&color(0.06, 0.09, 0.14, 0.90));
        let bg = D2D1_ROUNDED_RECT {
            rect: l.bar,
            radiusX: 12.0,
            radiusY: 12.0,
        };
        self.d2d_context.FillRoundedRectangle(&bg, &self.brush);

        self.brush.SetColor(&color(0.20, 0.26, 0.36, 0.85));
        self.d2d_context
            .DrawRoundedRectangle(&bg, &self.brush, 1.0, None);

        // Seek bar track
        self.brush.SetColor(&color(0.22, 0.27, 0.36, 0.9));
        self.d2d_context.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: l.seek_track,
                radiusX: 2.0,
                radiusY: 2.0,
            },
            &self.brush,
        );

        let ratio = if ui.duration > 0.0 {
            (ui.current_time / ui.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let fill_right = l.seek_track.left + (l.seek_track.right - l.seek_track.left) * ratio;

        self.brush.SetColor(&color(0.22, 0.74, 0.97, 1.0));
        self.d2d_context.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: l.seek_track.left,
                    top: l.seek_track.top,
                    right: fill_right,
                    bottom: l.seek_track.bottom,
                },
                radiusX: 2.0,
                radiusY: 2.0,
            },
            &self.brush,
        );

        // Scrubber thumb
        self.d2d_context.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: fill_right,
                    y: (l.seek_track.top + l.seek_track.bottom) * 0.5,
                },
                radiusX: 5.5,
                radiusY: 5.5,
            },
            &self.brush,
        );

        // Hover timestamp preview on seek bar
        if let Some(hr) = ui.hover_seek_ratio {
            if ui.duration > 0.0 {
                let hx = l.seek_track.left + (l.seek_track.right - l.seek_track.left) * hr;
                let preview = format_duration(ui.duration * (hr as f64));
                let pw: Vec<u16> = format!("{preview}\0").encode_utf16().collect();
                let tip_rect = D2D_RECT_F {
                    left: (hx - 30.0).max(l.bar.left),
                    top: l.bar.top - 28.0,
                    right: (hx + 30.0).min(l.bar.right),
                    bottom: l.bar.top - 6.0,
                };
                self.brush.SetColor(&color(0.06, 0.09, 0.14, 0.95));
                self.d2d_context.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: tip_rect,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &self.brush,
                );
                self.brush.SetColor(&color(0.95, 0.97, 1.0, 1.0));
                self.d2d_context.DrawText(
                    &pw[..pw.len() - 1],
                    &self.fmt_center,
                    &tip_rect,
                    &self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }

        // Left transport vector buttons
        self.draw_icon_button(
            l.btn_history,
            ui.drawer_open,
            ui.hover_target == HitTarget::HistoryBtn,
            |ctx, brush| {
                ctx.DrawGeometry(&self.icons.history_clock, brush, 1.8, Some(&self.stroke_round));
            },
        );

        self.draw_icon_button(
            l.btn_prev,
            false,
            ui.hover_target == HitTarget::PrevTrack,
            |ctx, brush| {
                ctx.FillGeometry(&self.icons.prev, brush, None);
                ctx.DrawGeometry(&self.icons.prev, brush, 1.4, Some(&self.stroke_round));
            },
        );

        self.draw_icon_button(
            l.btn_play,
            true,
            ui.hover_target == HitTarget::PlayPause,
            |ctx, brush| {
                if ui.is_playing {
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: 6.5,
                                top: 5.0,
                                right: 10.0,
                                bottom: 19.0,
                            },
                            radiusX: 1.2,
                            radiusY: 1.2,
                        },
                        brush,
                    );
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: 14.0,
                                top: 5.0,
                                right: 17.5,
                                bottom: 19.0,
                            },
                            radiusX: 1.2,
                            radiusY: 1.2,
                        },
                        brush,
                    );
                } else {
                    ctx.FillGeometry(&self.icons.play, brush, None);
                    ctx.DrawGeometry(&self.icons.play, brush, 1.4, Some(&self.stroke_round));
                }
            },
        );

        self.draw_icon_button(
            l.btn_next,
            false,
            ui.hover_target == HitTarget::NextTrack,
            |ctx, brush| {
                ctx.FillGeometry(&self.icons.next, brush, None);
                ctx.DrawGeometry(&self.icons.next, brush, 1.4, Some(&self.stroke_round));
            },
        );

        // Timecode
        let time_str = format!(
            "{} / {}\0",
            format_duration(ui.current_time),
            format_duration(ui.duration)
        );
        let time_w: Vec<u16> = time_str.encode_utf16().collect();
        self.brush.SetColor(&color(0.86, 0.90, 0.96, 1.0));
        if l.btn_mute.left > l.btn_next.right + 20.0 {
            self.d2d_context.DrawText(
                &time_w[..time_w.len() - 1],
                &self.fmt_mono,
                &D2D_RECT_F {
                    left: l.btn_next.right + 12.0,
                    top: l.btn_play.top,
                    right: l.btn_mute.left - 8.0,
                    bottom: l.btn_play.bottom,
                },
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }

        // Mute vector icon
        self.draw_icon_button(
            l.btn_mute,
            ui.muted,
            ui.hover_target == HitTarget::Mute,
            |ctx, brush| {
                ctx.DrawGeometry(&self.icons.speaker, brush, 1.8, Some(&self.stroke_round));
                if ui.muted || ui.volume <= 0.01 {
                    ctx.DrawLine(
                        D2D_POINT_2F { x: 16.5, y: 9.0 },
                        D2D_POINT_2F { x: 21.5, y: 15.0 },
                        brush,
                        1.8,
                        Some(&self.stroke_round),
                    );
                    ctx.DrawLine(
                        D2D_POINT_2F { x: 21.5, y: 9.0 },
                        D2D_POINT_2F { x: 16.5, y: 15.0 },
                        brush,
                        1.8,
                        Some(&self.stroke_round),
                    );
                } else {
                    ctx.DrawGeometry(&self.icons.wave_1, brush, 1.8, Some(&self.stroke_round));
                    if ui.volume > 0.45 {
                        ctx.DrawGeometry(&self.icons.wave_2, brush, 1.8, Some(&self.stroke_round));
                    }
                }
            },
        );

        // Volume slider track + fill + thumb
        self.brush.SetColor(&color(0.22, 0.27, 0.36, 0.9));
        self.d2d_context.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: l.vol_track,
                radiusX: 2.0,
                radiusY: 2.0,
            },
            &self.brush,
        );
        let vol_ratio = if ui.muted { 0.0 } else { ui.volume as f32 };
        let vol_fill = l.vol_track.left + (l.vol_track.right - l.vol_track.left) * vol_ratio;
        self.brush.SetColor(&color(0.90, 0.94, 0.99, 1.0));
        self.d2d_context.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: l.vol_track.left,
                    top: l.vol_track.top,
                    right: vol_fill,
                    bottom: l.vol_track.bottom,
                },
                radiusX: 2.0,
                radiusY: 2.0,
            },
            &self.brush,
        );
        self.d2d_context.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: vol_fill,
                    y: (l.vol_track.top + l.vol_track.bottom) * 0.5,
                },
                radiusX: 4.5,
                radiusY: 4.5,
            },
            &self.brush,
        );

        // Smart 0dB Broadband Compressor vector icon (0dB ceiling line + 4 equal-level bars)
        self.draw_icon_button(
            l.btn_compressor,
            ui.compressor_enabled,
            ui.hover_target == HitTarget::Compressor,
            |ctx, brush| {
                // Top 0 dB limiter ceiling bar
                ctx.DrawLine(
                    D2D_POINT_2F { x: 4.0, y: 5.5 },
                    D2D_POINT_2F { x: 20.0, y: 5.5 },
                    brush,
                    1.8,
                    Some(&self.stroke_round),
                );
                let bars = [(5.5, 9.5), (9.5, 8.5), (13.5, 9.0), (17.5, 10.5)];
                for &(bx, top_y) in &bars {
                    ctx.DrawLine(
                        D2D_POINT_2F { x: bx, y: top_y },
                        D2D_POINT_2F { x: bx, y: 18.5 },
                        brush,
                        2.1,
                        Some(&self.stroke_round),
                    );
                }
            },
        );

        // Speed text button (single-line, never wraps)
        let speed_label = format!("{:.2}x", ui.speed);
        let speed_trimmed = speed_label.trim_end_matches('0').trim_end_matches('.');
        let speed_display = if speed_trimmed.ends_with('x') {
            speed_trimmed.to_string()
        } else {
            format!("{speed_trimmed}x")
        };
        self.draw_text_button(
            l.btn_speed,
            &speed_display,
            (ui.speed - 1.0).abs() > 0.01,
            ui.hover_target == HitTarget::Speed,
        );

        // Repeat vector icon
        self.draw_icon_button(
            l.btn_loop,
            ui.looping,
            ui.hover_target == HitTarget::Loop,
            |ctx, brush| {
                ctx.DrawGeometry(&self.icons.repeat, brush, 1.8, Some(&self.stroke_round));
                ctx.DrawGeometry(&self.icons.repeat_heads, brush, 1.8, Some(&self.stroke_round));
            },
        );

        // Open File vector icon
        self.draw_icon_button(
            l.btn_open,
            false,
            ui.hover_target == HitTarget::OpenFile,
            |ctx, brush| {
                ctx.DrawGeometry(&self.icons.folder_open, brush, 1.75, Some(&self.stroke_round));
            },
        );

        // Fullscreen / Exit vector icon
        self.draw_icon_button(
            l.btn_fullscreen,
            ui.fullscreen,
            ui.hover_target == HitTarget::Fullscreen,
            |ctx, brush| {
                let geom = if ui.fullscreen {
                    &self.icons.minimize
                } else {
                    &self.icons.maximize
                };
                ctx.DrawGeometry(geom, brush, 1.85, Some(&self.stroke_round));
            },
        );

        // Floating tooltip on hovered control button
        if ui.hover_seek_ratio.is_none() {
            if let Some(tip) = tooltip_for_target(ui.hover_target, ui) {
                if let Some(rect) = l.rect_for_target(ui.hover_target) {
                    let cx = (rect.left + rect.right) * 0.5;
                    let tip_w = (tip.chars().count() as f32 * 6.8 + 18.0).max(64.0);
                    let tip_left = (cx - tip_w * 0.5).clamp(l.bar.left, (l.bar.right - tip_w).max(l.bar.left));
                    let tip_rect = D2D_RECT_F {
                        left: tip_left,
                        top: l.bar.top - 28.0,
                        right: tip_left + tip_w,
                        bottom: l.bar.top - 5.0,
                    };
                    self.brush.SetColor(&color(0.06, 0.09, 0.14, 0.95));
                    self.d2d_context.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: tip_rect,
                            radiusX: 6.0,
                            radiusY: 6.0,
                        },
                        &self.brush,
                    );
                    self.brush.SetColor(&color(0.22, 0.28, 0.38, 0.9));
                    self.d2d_context.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: tip_rect,
                            radiusX: 6.0,
                            radiusY: 6.0,
                        },
                        &self.brush,
                        1.0,
                        None,
                    );
                    self.brush.SetColor(&color(0.95, 0.97, 1.0, 1.0));
                    let tip_u16: Vec<u16> = format!("{tip}\0").encode_utf16().collect();
                    self.d2d_context.DrawText(
                        &tip_u16[..tip_u16.len() - 1],
                        &self.fmt_small,
                        &tip_rect,
                        &self.brush,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        }
    }

    unsafe fn draw_icon_button<F>(&self, rect: D2D_RECT_F, active: bool, hovered: bool, draw: F)
    where
        F: FnOnce(&ID2D1DeviceContext, &ID2D1SolidColorBrush),
    {
        if active {
            let alpha = if hovered { 0.28 } else { 0.18 };
            self.brush.SetColor(&color(0.22, 0.74, 0.97, alpha));
            self.d2d_context.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &self.brush,
            );
            self.brush.SetColor(&color(0.22, 0.74, 0.97, 1.0));
        } else if hovered {
            self.brush.SetColor(&color(1.0, 1.0, 1.0, 0.10));
            self.d2d_context.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &self.brush,
            );
            self.brush.SetColor(&color(0.98, 0.99, 1.0, 1.0));
        } else {
            self.brush.SetColor(&color(0.84, 0.89, 0.95, 1.0));
        }

        let icon_size = 18.0_f32;
        let scale = icon_size / 24.0;
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        let tx = cx - icon_size * 0.5;
        let ty = cy - icon_size * 0.5;
        let xform = matrix_scale_translate(scale, tx, ty);
        self.d2d_context.SetTransform(&xform);
        draw(&self.d2d_context, &self.brush);
        self.d2d_context.SetTransform(&matrix_identity());
    }

    unsafe fn draw_text_button(&self, rect: D2D_RECT_F, text: &str, active: bool, hovered: bool) {
        if active {
            let alpha = if hovered { 0.28 } else { 0.18 };
            self.brush.SetColor(&color(0.22, 0.74, 0.97, alpha));
            self.d2d_context.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &self.brush,
            );
            self.brush.SetColor(&color(0.22, 0.74, 0.97, 1.0));
        } else if hovered {
            self.brush.SetColor(&color(1.0, 1.0, 1.0, 0.10));
            self.d2d_context.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &self.brush,
            );
            self.brush.SetColor(&color(0.98, 0.99, 1.0, 1.0));
        } else {
            self.brush.SetColor(&color(0.84, 0.89, 0.95, 1.0));
        }
        let w: Vec<u16> = format!("{text}\0").encode_utf16().collect();
        self.d2d_context.DrawText(
            &w[..w.len() - 1],
            &self.fmt_center,
            &rect,
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    unsafe fn draw_osd(&self, w: f32, text: &str, alpha: f32) {
        let box_w = 240.0_f32;
        let left = (w - box_w) * 0.5;
        let rect = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left,
                top: 22.0,
                right: left + box_w,
                bottom: 54.0,
            },
            radiusX: 8.0,
            radiusY: 8.0,
        };
        self.brush.SetColor(&color(0.06, 0.09, 0.14, 0.90 * alpha));
        self.d2d_context.FillRoundedRectangle(&rect, &self.brush);
        self.brush.SetColor(&color(0.22, 0.74, 0.97, 0.75 * alpha));
        self.d2d_context
            .DrawRoundedRectangle(&rect, &self.brush, 1.0, None);
        self.brush.SetColor(&color(0.96, 0.98, 1.0, alpha));
        let wtext: Vec<u16> = format!("{text}\0").encode_utf16().collect();
        self.d2d_context.DrawText(
            &wtext[..wtext.len() - 1],
            &self.fmt_center,
            &rect.rect,
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

fn tooltip_for_target(target: HitTarget, ui: &UiSnapshot) -> Option<String> {
    match target {
        HitTarget::HistoryBtn => Some("Historial (H)".to_string()),
        HitTarget::PrevTrack => Some("Anterior (P)".to_string()),
        HitTarget::PlayPause => Some(if ui.is_playing {
            "Pausar (Space)".to_string()
        } else {
            "Reproducir (Space)".to_string()
        }),
        HitTarget::NextTrack => Some("Siguiente (N)".to_string()),
        HitTarget::Mute => Some(if ui.muted {
            "Activar sonido (M)".to_string()
        } else {
            "Silenciar (M)".to_string()
        }),
        HitTarget::Compressor => Some(if ui.compressor_enabled {
            "Compresor 0 dB: Activo (C)".to_string()
        } else {
            "Compresor 0 dB: Inactivo (C)".to_string()
        }),
        HitTarget::Speed => Some("Velocidad ([ / ])".to_string()),
        HitTarget::Loop => Some("Repetir (R)".to_string()),
        HitTarget::OpenFile => Some("Abrir archivo (O)".to_string()),
        HitTarget::Fullscreen => Some(if ui.fullscreen {
            "Salir de pantalla completa (F)".to_string()
        } else {
            "Pantalla completa (F)".to_string()
        }),
        _ => None,
    }
}

unsafe fn build_vector_icons(factory: &ID2D1Factory) -> Result<VectorIcons> {
    // Play triangle (optically balanced)
    let play = factory.CreatePathGeometry()?;
    {
        let sink = play.Open()?;
        sink.BeginFigure(pt(7.5, 4.5), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&[pt(18.5, 12.0), pt(7.5, 19.5)]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }

    // Prev track: vertical bar + left triangle
    let prev = factory.CreatePathGeometry()?;
    {
        let sink = prev.Open()?;
        sink.BeginFigure(pt(5.5, 5.5), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&[pt(7.0, 5.5), pt(7.0, 18.5), pt(5.5, 18.5)]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);

        sink.BeginFigure(pt(18.0, 5.5), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&[pt(9.5, 12.0), pt(18.0, 18.5)]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }

    // Next track: right triangle + vertical bar
    let next = factory.CreatePathGeometry()?;
    {
        let sink = next.Open()?;
        sink.BeginFigure(pt(6.0, 5.5), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&[pt(14.5, 12.0), pt(6.0, 18.5)]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);

        sink.BeginFigure(pt(17.0, 5.5), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&[pt(18.5, 5.5), pt(18.5, 18.5), pt(17.0, 18.5)]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }

    // Speaker polygon
    let speaker = factory.CreatePathGeometry()?;
    {
        let sink = speaker.Open()?;
        sink.BeginFigure(pt(3.5, 9.5), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[
            pt(7.5, 9.5),
            pt(12.5, 5.5),
            pt(12.5, 18.5),
            pt(7.5, 14.5),
            pt(3.5, 14.5),
        ]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }

    // Volume wave 1
    let wave_1 = factory.CreatePathGeometry()?;
    {
        let sink = wave_1.Open()?;
        sink.BeginFigure(pt(15.5, 8.8), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: pt(15.5, 15.2),
            size: D2D_SIZE_F {
                width: 4.5,
                height: 4.5,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    // Volume wave 2
    let wave_2 = factory.CreatePathGeometry()?;
    {
        let sink = wave_2.Open()?;
        sink.BeginFigure(pt(18.2, 6.2), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: pt(18.2, 17.8),
            size: D2D_SIZE_F {
                width: 8.2,
                height: 8.2,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    // Repeat loop strokes
    let repeat = factory.CreatePathGeometry()?;
    {
        let sink = repeat.Open()?;
        sink.BeginFigure(pt(4.0, 11.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(4.0, 8.0), pt(6.5, 6.5), pt(19.0, 6.5)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(20.0, 13.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(20.0, 16.0), pt(17.5, 17.5), pt(5.0, 17.5)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    let repeat_heads = factory.CreatePathGeometry()?;
    {
        let sink = repeat_heads.Open()?;
        sink.BeginFigure(pt(16.5, 4.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(19.5, 6.5), pt(16.5, 9.0)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(7.5, 15.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(4.5, 17.5), pt(7.5, 20.0)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    // Folder Open icon
    let folder_open = factory.CreatePathGeometry()?;
    {
        let sink = folder_open.Open()?;
        // Back folder outline
        sink.BeginFigure(pt(3.5, 18.5), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[
            pt(3.5, 6.5),
            pt(9.5, 6.5),
            pt(11.5, 8.5),
            pt(19.5, 8.5),
            pt(19.5, 11.0),
        ]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        // Open front flap
        sink.BeginFigure(pt(3.5, 18.5), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(6.2, 11.5), pt(21.0, 11.5), pt(18.5, 18.5)]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }

    // Maximize 4 corner brackets
    let maximize = factory.CreatePathGeometry()?;
    {
        let sink = maximize.Open()?;
        sink.BeginFigure(pt(4.5, 9.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(4.5, 4.5), pt(9.0, 4.5)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(15.0, 4.5), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(19.5, 4.5), pt(19.5, 9.0)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(19.5, 15.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(19.5, 19.5), pt(15.0, 19.5)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(9.0, 19.5), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(4.5, 19.5), pt(4.5, 15.0)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    // Minimize 4 inward corner brackets
    let minimize = factory.CreatePathGeometry()?;
    {
        let sink = minimize.Open()?;
        sink.BeginFigure(pt(4.5, 9.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(9.0, 9.0), pt(9.0, 4.5)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(15.0, 4.5), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(15.0, 9.0), pt(19.5, 9.0)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(19.5, 15.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(15.0, 15.0), pt(15.0, 19.5)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(9.0, 19.5), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&[pt(9.0, 15.0), pt(4.5, 15.0)]);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    // History / Playlist lines + dot icon
    let history_clock = factory.CreatePathGeometry()?;
    {
        let sink = history_clock.Open()?;
        sink.BeginFigure(pt(4.5, 7.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLine(pt(19.5, 7.0));
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(4.5, 12.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLine(pt(19.5, 12.0));
        sink.EndFigure(D2D1_FIGURE_END_OPEN);

        sink.BeginFigure(pt(4.5, 17.0), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLine(pt(14.5, 17.0));
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    Ok(VectorIcons {
        play,
        prev,
        next,
        speaker,
        wave_1,
        wave_2,
        repeat,
        repeat_heads,
        folder_open,
        maximize,
        minimize,
        history_clock,
    })
}

const fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

fn compute_video_rect(win_w: u32, win_h: u32, video_size: Option<(u32, u32)>) -> RECT {
    let w = win_w as i32;
    let h = win_h as i32;
    let Some((vw, vh)) = video_size else {
        return RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
    };
    let win_aspect = (win_w as f64) / (win_h.max(1) as f64);
    let vid_aspect = (vw as f64) / (vh.max(1) as f64);

    if win_aspect > vid_aspect {
        let target_w = ((win_h as f64) * vid_aspect).round() as i32;
        let offset_x = (w - target_w) / 2;
        RECT {
            left: offset_x,
            top: 0,
            right: offset_x + target_w,
            bottom: h,
        }
    } else {
        let target_h = ((win_w as f64) / vid_aspect).round() as i32;
        let offset_y = (h - target_h) / 2;
        RECT {
            left: 0,
            top: offset_y,
            right: w,
            bottom: offset_y + target_h,
        }
    }
}

const fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

const fn matrix_identity() -> Matrix3x2 {
    Matrix3x2 {
        M11: 1.0,
        M12: 0.0,
        M21: 0.0,
        M22: 1.0,
        M31: 0.0,
        M32: 0.0,
    }
}

const fn matrix_scale_translate(scale: f32, tx: f32, ty: f32) -> Matrix3x2 {
    Matrix3x2 {
        M11: scale,
        M12: 0.0,
        M21: 0.0,
        M22: scale,
        M31: tx,
        M32: ty,
    }
}
