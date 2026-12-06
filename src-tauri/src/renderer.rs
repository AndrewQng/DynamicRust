use crate::backdrop::CompositionBackdrop;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, ID2D1Bitmap, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory,
    ID2D1Factory1, ID2D1GradientStopCollection, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_CREATION_PROPERTIES, D2D1_DEBUG_LEVEL_NONE, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_DEFAULT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
    D2D1_THREADING_MODE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory5, IDWriteFontCollection,
    IDWriteInMemoryFontFileLoader, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};

static FONT_INTER: &[u8] = include_bytes!("../fonts/Inter.ttf");
static FONT_JAKARTA: &[u8] = include_bytes!("../fonts/PlusJakartaSans.ttf");
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
    DXGI_CREATE_FACTORY_FLAGS, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn u8(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }

    pub fn from_hex(hex: &str, a: f32) -> Self {
        let s = hex.trim().trim_start_matches('#');
        if s.len() == 6 {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(56);
            let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(189);
            let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(248);
            return Self::u8(r, g, b, a);
        }
        Self::u8(56, 189, 248, a)
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub fn to_d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a.clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct TextFormatKey {
    family: String,
    size_tenths: u32,
    weight: u16,
    align: TextAlign,
    wrap: bool,
}

pub struct DecodedArt {
    pub bitmap: ID2D1Bitmap,
    pub backdrop: Option<ID2D1Bitmap>,
    pub content_rect: D2D_RECT_F,
    pub tint: Rgba,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CapsuleStopKey {
    preset_id: u8,
    alpha_q: u8,
    spec_q: u8,
    is_studio: bool,
    has_live_blur: bool,
}

/// Cached Direct2D gradient stop collections reused across 240Hz frames (ZERO per-frame COM allocs!).
struct CapsuleStopCache {
    key: CapsuleStopKey,
    base: Option<ID2D1GradientStopCollection>,
    scrim: Option<ID2D1GradientStopCollection>,
    sheen: Option<ID2D1GradientStopCollection>,
    caustic: Option<ID2D1GradientStopCollection>,
    cap_fresnel: Option<ID2D1GradientStopCollection>,
    inner_bevel: Option<ID2D1GradientStopCollection>,
    rim: Option<ID2D1GradientStopCollection>,
}

pub struct NativeRenderer {
    _d3d_device: ID3D11Device,
    d3d_context: ID3D11DeviceContext,
    dxgi_device3: Option<IDXGIDevice3>,
    _d2d_device: ID2D1Device,
    d2d_factory: ID2D1Factory1,
    pub dc: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    backdrop: Option<CompositionBackdrop>,
    dcomp_fallback: Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionVisual)>,
    dwrite: IDWriteFactory,
    fonts_loaded: bool,
    _font_loader: Option<IDWriteInMemoryFontFileLoader>,
    custom_fonts: Option<IDWriteFontCollection>,
    wic: IWICImagingFactory,
    brush: ID2D1SolidColorBrush,
    round_stroke: Option<windows::Win32::Graphics::Direct2D::ID2D1StrokeStyle>,
    capsule_stops: Option<CapsuleStopCache>,
    format_cache: HashMap<TextFormatKey, IDWriteTextFormat>,
    pub phys_w: u32,
    pub phys_h: u32,
    pub dpi: f32,
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

impl NativeRenderer {
    pub fn new(hwnd: HWND, phys_w: u32, phys_h: u32, dpi: f32) -> Result<Self, String> {
        unsafe {
            let mut d3d_device = None;
            let mut d3d_context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                Some(&mut d3d_context),
            )
            .map_err(|e| format!("D3D11CreateDevice failed: {e}"))?;
            let d3d_device = d3d_device.ok_or("No D3D11 device")?;
            let d3d_context = d3d_context.ok_or("No D3D11 immediate context")?;
            let dxgi_device: IDXGIDevice = d3d_device
                .cast()
                .map_err(|e| format!("Cast IDXGIDevice failed: {e}"))?;
            let dxgi_device3: Option<IDXGIDevice3> = d3d_device.cast().ok();

            let d2d_device = D2D1CreateDevice(
                &dxgi_device,
                Some(&D2D1_CREATION_PROPERTIES {
                    threadingMode: D2D1_THREADING_MODE_SINGLE_THREADED,
                    debugLevel: D2D1_DEBUG_LEVEL_NONE,
                    options: D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
                }),
            )
            .map_err(|e| format!("D2D1CreateDevice failed: {e}"))?;

            let d2d_factory: ID2D1Factory1 = d2d_device
                .GetFactory()
                .map_err(|e| format!("GetFactory failed: {e}"))?
                .cast()
                .map_err(|e| format!("Cast ID2D1Factory1 failed: {e}"))?;

            let dc = d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| format!("CreateDeviceContext failed: {e}"))?;
            dc.SetDpi(dpi, dpi);

            let dxgi_factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))
                .map_err(|e| format!("CreateDXGIFactory2 failed: {e}"))?;

            let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: phys_w.max(64),
                Height: phys_h.max(64),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };

            let swap_chain = dxgi_factory
                .CreateSwapChainForComposition(&d3d_device, &sc_desc, None)
                .map_err(|e| format!("CreateSwapChainForComposition failed: {e}"))?;

            // Prefer Windows.UI.Composition for REAL-TIME 240Hz GPU Gaussian-blurred rounded backdrop!
            // Fall back cleanly to classic IDCompositionDevice if unavailable on legacy Windows builds.
            let (backdrop, dcomp_fallback) =
                match CompositionBackdrop::new(hwnd, &swap_chain, phys_w, phys_h) {
                    Ok(b) => (Some(b), None),
                    Err(_) => {
                        let dcomp_device: IDCompositionDevice =
                            DCompositionCreateDevice(&dxgi_device)
                                .map_err(|e| format!("DCompositionCreateDevice failed: {e}"))?;
                        let dcomp_target = dcomp_device
                            .CreateTargetForHwnd(hwnd, true)
                            .map_err(|e| format!("CreateTargetForHwnd failed: {e}"))?;
                        let dcomp_visual = dcomp_device
                            .CreateVisual()
                            .map_err(|e| format!("CreateVisual failed: {e}"))?;
                        dcomp_visual
                            .SetContent(&swap_chain)
                            .map_err(|e| format!("SetContent failed: {e}"))?;
                        dcomp_target
                            .SetRoot(&dcomp_visual)
                            .map_err(|e| format!("SetRoot failed: {e}"))?;
                        dcomp_device
                            .Commit()
                            .map_err(|e| format!("DComp Commit failed: {e}"))?;
                        (None, Some((dcomp_device, dcomp_target, dcomp_visual)))
                    }
                };

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;

            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("CoCreateInstance WIC failed: {e}"))?;

            let brush = dc
                .CreateSolidColorBrush(&Rgba::new(1.0, 1.0, 1.0, 1.0).to_d2d(), None)
                .map_err(|e| format!("CreateSolidColorBrush failed: {e}"))?;

            let round_stroke = ID2D1Factory::CreateStrokeStyle(
                &d2d_factory,
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    ..Default::default()
                },
                None,
            )
            .ok();

            let mut renderer = Self {
                _d3d_device: d3d_device,
                d3d_context,
                dxgi_device3,
                _d2d_device: d2d_device,
                d2d_factory,
                dc,
                swap_chain,
                backdrop,
                dcomp_fallback,
                dwrite,
                fonts_loaded: false,
                _font_loader: None,
                custom_fonts: None,
                wic,
                brush,
                round_stroke,
                capsule_stops: None,
                format_cache: HashMap::new(),
                phys_w,
                phys_h,
                dpi,
            };
            renderer.bind_swapchain_target()?;
            Ok(renderer)
        }
    }

    fn bind_swapchain_target(&mut self) -> Result<(), String> {
        unsafe {
            let surface: IDXGISurface = self
                .swap_chain
                .GetBuffer(0)
                .map_err(|e| format!("SwapChain GetBuffer failed: {e}"))?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target: ID2D1Bitmap1 = self
                .dc
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))
                .map_err(|e| format!("CreateBitmapFromDxgiSurface failed: {e}"))?;
            self.dc.SetTarget(&target);
            self.dc.SetDpi(self.dpi, self.dpi);
            Ok(())
        }
    }

    pub fn resize(&mut self, phys_w: u32, phys_h: u32, dpi: f32) {
        let w = phys_w.max(64);
        let h = phys_h.max(64);
        if w == self.phys_w && h == self.phys_h && (dpi - self.dpi).abs() < 0.1 {
            return;
        }
        self.phys_w = w;
        self.phys_h = h;
        self.dpi = dpi;
        unsafe {
            self.dc.SetTarget(None);
            if self
                .swap_chain
                .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, Default::default())
                .is_ok()
            {
                let _ = self.bind_swapchain_target();
                if let Some(ref b) = self.backdrop {
                    b.resize_surface(w, h);
                }
                if let Some((ref dcomp, _, _)) = self.dcomp_fallback {
                    let _ = dcomp.Commit();
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_backdrop(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        preset: &str,
        opacity: f32,
    ) {
        let scale = (self.dpi / 96.0).max(1.0);
        if let Some(ref mut b) = self.backdrop {
            let frosted = preset == "frosted" || preset == "smoked";
            b.set_frosted_mode(frosted);
            b.update_capsule(x, y, w, h, r, scale, opacity);
        }
    }

    /// Releases Direct2D caches, clears D3D11 immediate context bindings, and calls IDXGIDevice3::Trim()
    /// to reclaim GPU staging buffers & driver working-set RAM when idle (Microsoft Learn best practice).
    pub fn trim_gpu_memory(&mut self) {
        self.format_cache.clear();
        self.capsule_stops = None;
        unsafe {
            self.d3d_context.ClearState();
            if let Some(ref dxgi3) = self.dxgi_device3 {
                dxgi3.Trim();
            }
        }
    }

    fn ensure_embedded_fonts(&mut self) {
        if !self.fonts_loaded {
            self.fonts_loaded = true;
            let (loader, col) = load_embedded_fonts(&self.dwrite);
            self._font_loader = loader;
            self.custom_fonts = col;
        }
    }

    pub fn begin_frame(&self, sharpness: &str) {
        unsafe {
            self.dc.BeginDraw();
            let mode = match sharpness {
                "native" => D2D1_TEXT_ANTIALIAS_MODE_DEFAULT,
                _ => D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
            };
            self.dc.SetTextAntialiasMode(mode);
            self.dc.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    pub fn end_frame(&self, vsync: bool) {
        unsafe {
            let _ = self.dc.EndDraw(None, None);
            let sync = if vsync { 1 } else { 0 };
            let _ = self.swap_chain.Present(sync, Default::default());
        }
    }

    pub fn set_brush(&self, color: Rgba) {
        unsafe {
            self.brush.SetColor(&color.to_d2d());
        }
    }

    pub fn fill_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba) {
        if w <= 0.0 || h <= 0.0 || color.a <= 0.001 {
            return;
        }
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        self.set_brush(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.dc.FillRoundedRectangle(&rr, &self.brush);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_rounded_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke: f32,
        color: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 || color.a <= 0.001 {
            return;
        }
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        self.set_brush(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.dc.DrawRoundedRectangle(&rr, &self.brush, stroke, None);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Rgba) {
        if r <= 0.0 || color.a <= 0.001 {
            return;
        }
        self.set_brush(color);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.dc.FillEllipse(&el, &self.brush);
        }
    }

    pub fn draw_circle(&self, cx: f32, cy: f32, r: f32, stroke: f32, color: Rgba) {
        if r <= 0.0 || color.a <= 0.001 {
            return;
        }
        self.set_brush(color);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.dc.DrawEllipse(&el, &self.brush, stroke, None);
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: f32, color: Rgba) {
        self.set_brush(color);
        unsafe {
            self.dc.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                &self.brush,
                stroke,
                self.round_stroke.as_ref(),
            );
        }
    }

    pub fn fill_triangle(&self, p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), color: Rgba) {
        unsafe {
            let Ok(geo) = self.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(D2D_POINT_2F { x: p1.0, y: p1.1 }, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(D2D_POINT_2F { x: p2.0, y: p2.1 });
            sink.AddLine(D2D_POINT_2F { x: p3.0, y: p3.1 });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
            self.set_brush(color);
            self.dc.FillGeometry(&geo, &self.brush, None);
        }
    }

    pub fn push_rect_clip(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            self.dc.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
    }

    pub fn pop_rect_clip(&self) {
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }

    fn ensure_capsule_stops(
        &mut self,
        preset: &str,
        glass_alpha: f32,
        specular: f32,
        is_studio: bool,
    ) {
        let has_live_blur = self.backdrop.is_some();
        let preset_id = match preset {
            "frosted" => 1u8,
            "smoked" => 2u8,
            "crystal" => 3u8,
            _ => 0u8,
        };
        let alpha = glass_alpha.clamp(0.20, 0.92);
        let spec = specular.clamp(0.0, 1.0);
        let key = CapsuleStopKey {
            preset_id,
            alpha_q: (alpha * 100.0).round() as u8,
            spec_q: (spec * 100.0).round() as u8,
            is_studio,
            has_live_blur,
        };
        if self.capsule_stops.as_ref().map(|c| c.key) == Some(key) {
            return;
        }

        let studio_floor = if is_studio { 0.05 } else { 0.0 };
        let is_liquid = preset_id == 0;
        let boost = if is_liquid { 1.35 } else { 1.0 };

        let (c_top, c_mid, c_bot) = match preset_id {
            1 => (
                Rgba::u8(48, 60, 80, (alpha * 0.62 + 0.14 + studio_floor).min(0.88)),
                Rgba::u8(28, 36, 52, (alpha * 0.68 + 0.16 + studio_floor).min(0.90)),
                Rgba::u8(20, 26, 38, (alpha * 0.72 + 0.18 + studio_floor).min(0.92)),
            ),
            2 => (
                Rgba::u8(16, 18, 26, (alpha * 0.76 + 0.28).min(0.95)),
                Rgba::u8(9, 11, 17, (alpha * 0.82 + 0.30).min(0.96)),
                Rgba::u8(5, 7, 11, (alpha * 0.86 + 0.32).min(0.97)),
            ),
            3 => (
                Rgba::u8(190, 224, 255, (alpha * 0.22 + studio_floor * 0.6).clamp(0.05, 0.34)),
                Rgba::u8(24, 38, 60, (alpha * 0.30 + studio_floor).clamp(0.08, 0.48)),
                Rgba::u8(160, 220, 255, (alpha * 0.24 + studio_floor * 0.6).clamp(0.06, 0.36)),
            ),
            _ => {
                let t = ((alpha - 0.20) / 0.68).clamp(0.0, 1.0);
                let mid_a = if has_live_blur {
                    (0.10 + t * 0.44 + studio_floor).clamp(0.10, 0.62)
                } else {
                    (0.32 + t * 0.48 + studio_floor).clamp(0.32, 0.86)
                };
                (
                    Rgba::u8(185, 224, 255, (mid_a * 0.46).clamp(0.06, 0.32)),
                    Rgba::u8(14, 22, 36, mid_a),
                    Rgba::u8(145, 212, 255, (mid_a * 0.50).clamp(0.07, 0.34)),
                )
            }
        };

        let mk = |stops: &[D2D1_GRADIENT_STOP]| -> Option<ID2D1GradientStopCollection> {
            unsafe {
                ID2D1RenderTarget::CreateGradientStopCollection(
                    &self.dc,
                    stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )
                .ok()
            }
        };

        let base = mk(&[
            D2D1_GRADIENT_STOP { position: 0.0, color: c_top.to_d2d() },
            D2D1_GRADIENT_STOP { position: if is_liquid { 0.42 } else { 0.55 }, color: c_mid.to_d2d() },
            D2D1_GRADIENT_STOP { position: 1.0, color: c_bot.to_d2d() },
        ]);

        let scrim_top = if is_liquid || preset_id == 3 { 0.08 } else { 0.22 };
        let scrim_bot = if is_liquid || preset_id == 3 { 0.22 } else { 0.44 };
        let scrim = mk(&[
            D2D1_GRADIENT_STOP { position: 0.0, color: Rgba::u8(8, 12, 22, scrim_top).to_d2d() },
            D2D1_GRADIENT_STOP { position: 1.0, color: Rgba::u8(6, 10, 18, scrim_bot).to_d2d() },
        ]);

        let (sheen, caustic, cap_fresnel, inner_bevel, rim) = if spec > 0.02 {
            let s = mk(&[
                D2D1_GRADIENT_STOP { position: 0.0, color: Rgba::new(1.0, 1.0, 1.0, (0.28 * spec * boost).min(0.46)).to_d2d() },
                D2D1_GRADIENT_STOP { position: 0.42, color: Rgba::u8(175, 228, 255, (0.09 * spec * boost).min(0.18)).to_d2d() },
                D2D1_GRADIENT_STOP { position: 1.0, color: Rgba::new(1.0, 1.0, 1.0, 0.0).to_d2d() },
            ]);
            let (ca, cf, ib) = if is_liquid || preset_id == 3 {
                (
                    mk(&[
                        D2D1_GRADIENT_STOP { position: 0.0, color: Rgba::u8(215, 244, 255, (0.32 * spec).min(0.38)).to_d2d() },
                        D2D1_GRADIENT_STOP { position: 0.50, color: Rgba::u8(150, 218, 255, (0.10 * spec).min(0.14)).to_d2d() },
                        D2D1_GRADIENT_STOP { position: 1.0, color: Rgba::new(1.0, 1.0, 1.0, 0.0).to_d2d() },
                    ]),
                    mk(&[
                        D2D1_GRADIENT_STOP { position: 0.0, color: Rgba::u8(230, 246, 255, (0.28 * spec).min(0.32)).to_d2d() },
                        D2D1_GRADIENT_STOP { position: 0.55, color: Rgba::u8(165, 224, 255, (0.07 * spec).min(0.10)).to_d2d() },
                        D2D1_GRADIENT_STOP { position: 1.0, color: Rgba::new(1.0, 1.0, 1.0, 0.0).to_d2d() },
                    ]),
                    mk(&[
                        D2D1_GRADIENT_STOP { position: 0.0, color: Rgba::new(1.0, 1.0, 1.0, 0.28 * spec).to_d2d() },
                        D2D1_GRADIENT_STOP { position: 0.5, color: Rgba::u8(12, 22, 38, 0.14 * spec).to_d2d() },
                        D2D1_GRADIENT_STOP { position: 1.0, color: Rgba::u8(210, 240, 255, 0.34 * spec).to_d2d() },
                    ]),
                )
            } else {
                (None, None, None)
            };
            let rm = mk(&[
                D2D1_GRADIENT_STOP { position: 0.0, color: Rgba::new(1.0, 1.0, 1.0, (0.78 * spec * boost).min(0.95)).to_d2d() },
                D2D1_GRADIENT_STOP { position: 0.28, color: Rgba::u8(168, 232, 255, (0.36 * spec * boost).min(0.55)).to_d2d() },
                D2D1_GRADIENT_STOP { position: 0.54, color: Rgba::new(1.0, 1.0, 1.0, (0.14 * spec).min(0.22)).to_d2d() },
                D2D1_GRADIENT_STOP { position: 0.78, color: Rgba::u8(255, 218, 200, (0.26 * spec * boost).min(0.40)).to_d2d() },
                D2D1_GRADIENT_STOP { position: 1.0, color: Rgba::u8(226, 246, 255, (0.68 * spec * boost).min(0.88)).to_d2d() },
            ]);
            (s, ca, cf, ib, rm)
        } else {
            (None, None, None, None, None)
        };

        self.capsule_stops = Some(CapsuleStopCache {
            key,
            base,
            scrim,
            sheen,
            caustic,
            cap_fresnel,
            inner_bevel,
            rim,
        });
    }

    /// Draws the signature multi-layer Liquid Glass capsule purely on GPU via Direct2D
    /// using cached GradientStopCollections (ZERO per-frame stop allocations!).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_liquid_capsule(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        preset: &str,
        glass_alpha: f32,
        specular: f32,
        shadow_intensity: f32,
        is_studio: bool,
        ambient_art: Option<&DecodedArt>,
        ambient_opacity: f32,
    ) {
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);

        // 1. 9-layer cubic-feathered Gaussian drop shadow (50% fewer GPU fills, zero banding, or Off at 0%)
        let sh = shadow_intensity.clamp(0.0, 1.0);
        if sh > 0.005 {
            const LAYERS: usize = 9;
            for i in 0..LAYERS {
                let t = (i as f32 + 0.5) / (LAYERS as f32);
                let inv = 1.0 - t;
                let spread_x = inv * 9.0;
                let spread_top = inv * 5.0;
                let spread_bot = inv * 10.5;
                let y_off = inv * 5.8 + 1.0;
                let layer_a = sh * (0.012 + 0.068 * t * t);
                self.fill_rounded_rect(
                    x - spread_x,
                    y - spread_top + y_off,
                    w + spread_x * 2.0,
                    h + spread_top + spread_bot,
                    rad + spread_x * 0.85,
                    Rgba::new(0.0, 0.0, 0.0, layer_a),
                );
            }
        }

        self.ensure_capsule_stops(preset, glass_alpha, specular, is_studio);
        let Some(ref cache) = self.capsule_stops else {
            return;
        };
        let is_liquid = cache.key.preset_id == 0;
        let is_crystal = cache.key.preset_id == 3;
        let spec = specular.clamp(0.0, 1.0);

        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };

        unsafe {
            // 2. Base glass gradient fill (reusing cached stop collection!)
            if let Some(ref sc) = cache.base {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x, y },
                    endPoint: D2D_POINT_2F {
                        x: x + w * if is_liquid { 0.12 } else { 0.35 },
                        y: y + h,
                    },
                };
                if let Ok(brush) = self.dc.CreateLinearGradientBrush(&props, None, sc) {
                    self.dc.FillRoundedRectangle(&rr, &brush);
                }
            }

            // 3. Subtle translucent music video / album artwork sheen inside the glass capsule
            if let Some(art) = ambient_art {
                if ambient_opacity > 0.01 {
                    if let Some(ref bg) = art.backdrop {
                        let bg_op = if is_liquid || is_crystal {
                            (ambient_opacity * 0.45).clamp(0.0, 0.34)
                        } else {
                            ambient_opacity.clamp(0.0, 0.65)
                        };
                        self.draw_rounded_bitmap_raw(bg, x, y, w, h, rad, None, bg_op);
                        if let Some(ref sc) = cache.scrim {
                            let lprops = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                                startPoint: D2D_POINT_2F { x, y },
                                endPoint: D2D_POINT_2F { x, y: y + h },
                            };
                            if let Ok(brush) = self.dc.CreateLinearGradientBrush(&lprops, None, sc)
                            {
                                self.dc.FillRoundedRectangle(&rr, &brush);
                            }
                        }
                    } else {
                        let tint = art.tint;
                        let amb_stops = [
                            D2D1_GRADIENT_STOP { position: 0.0, color: tint.with_alpha(0.24).to_d2d() },
                            D2D1_GRADIENT_STOP { position: 1.0, color: tint.with_alpha(0.0).to_d2d() },
                        ];
                        if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                            &self.dc,
                            &amb_stops,
                            D2D1_GAMMA_2_2,
                            D2D1_EXTEND_MODE_CLAMP,
                        ) {
                            let rprops = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                                center: D2D_POINT_2F { x: x + w * 0.22, y: y + h * 0.38 },
                                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                                radiusX: w * 0.65,
                                radiusY: h * 0.85,
                            };
                            if let Ok(brush) = self.dc.CreateRadialGradientBrush(&rprops, None, &sc)
                            {
                                self.dc.FillRoundedRectangle(&rr, &brush);
                            }
                        }
                    }
                }
            }

            // 4. Liquid Glass 3D Lens Optics (all reusing cached GradientStopCollections!)
            if spec > 0.02 {
                if let Some(ref sc) = cache.sheen {
                    let rprops = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: D2D_POINT_2F { x: x + w * 0.5, y: y - h * 0.06 },
                        gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                        radiusX: w * 0.62,
                        radiusY: (h * 0.52).max(22.0),
                    };
                    if let Ok(brush) = self.dc.CreateRadialGradientBrush(&rprops, None, sc) {
                        self.dc.FillRoundedRectangle(&rr, &brush);
                    }
                }

                if let Some(ref sc) = cache.caustic {
                    let rprops = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: D2D_POINT_2F { x: x + w * 0.5, y: y + h + h * 0.14 },
                        gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                        radiusX: w * 0.56,
                        radiusY: (h * 0.52).max(20.0),
                    };
                    if let Ok(brush) = self.dc.CreateRadialGradientBrush(&rprops, None, sc) {
                        self.dc.FillRoundedRectangle(&rr, &brush);
                    }
                }

                if let Some(ref sc) = cache.cap_fresnel {
                    for cap_x in [x + 2.0, x + w - 2.0] {
                        let rprops = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                            center: D2D_POINT_2F { x: cap_x, y: y + h * 0.52 },
                            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                            radiusX: (rad * 1.15).max(16.0),
                            radiusY: (h * 0.62).max(18.0),
                        };
                        if let Ok(brush) = self.dc.CreateRadialGradientBrush(&rprops, None, sc) {
                            self.dc.FillRoundedRectangle(&rr, &brush);
                        }
                    }
                }

                if let Some(ref sc) = cache.inner_bevel {
                    let inner_rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: x + 2.2,
                            top: y + 2.2,
                            right: (x + w - 2.2).max(x + 3.0),
                            bottom: (y + h - 2.2).max(y + 3.0),
                        },
                        radiusX: (rad - 2.2).max(1.0),
                        radiusY: (rad - 2.2).max(1.0),
                    };
                    let lprops = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: D2D_POINT_2F { x, y },
                        endPoint: D2D_POINT_2F { x, y: y + h },
                    };
                    if let Ok(brush) = self.dc.CreateLinearGradientBrush(&lprops, None, sc) {
                        self.dc.DrawRoundedRectangle(&inner_rr, &brush, 1.6, None);
                    }
                }

                if is_liquid {
                    let outer_rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: x - 0.5,
                            top: y - 0.5,
                            right: x + w + 0.5,
                            bottom: y + h + 0.5,
                        },
                        radiusX: rad + 0.5,
                        radiusY: rad + 0.5,
                    };
                    self.set_brush(Rgba::u8(8, 16, 30, 0.30));
                    self.dc.DrawRoundedRectangle(&outer_rr, &self.brush, 1.0, None);
                }

                if let Some(ref sc) = cache.rim {
                    let lprops = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: D2D_POINT_2F { x, y },
                        endPoint: D2D_POINT_2F { x: x + w, y: y + h },
                    };
                    if let Ok(brush) = self.dc.CreateLinearGradientBrush(&lprops, None, sc) {
                        self.dc.DrawRoundedRectangle(
                            &rr,
                            &brush,
                            if is_liquid { 1.35 } else { 1.15 },
                            None,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_rounded_bitmap_raw(
        &self,
        bitmap: &ID2D1Bitmap,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        src_rect: Option<D2D_RECT_F>,
        opacity: f32,
    ) {
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                radiusX: r,
                radiusY: r,
            };
            let Ok(geom) = self.d2d_factory.CreateRoundedRectangleGeometry(&rr) else {
                return;
            };
            let params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rr.rect,
                geometricMask: std::mem::ManuallyDrop::new(Some(geom.into())),
                maskAntialiasMode:
                    windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: windows_numerics_identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.dc.PushLayer(&params, None);
            ID2D1RenderTarget::DrawBitmap(
                &self.dc,
                bitmap,
                Some(&rr.rect),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                src_rect.as_ref().map(|r| r as *const D2D_RECT_F),
            );
            self.dc.PopLayer();
            let mut params = params;
            std::mem::ManuallyDrop::drop(&mut params.geometricMask);
            std::mem::ManuallyDrop::drop(&mut params.opacityBrush);
        }
    }

    /// Draws decoded album art with automatic black-bar trim + crisp `object-fit: cover` center-crop!
    pub fn draw_art_cover(&self, art: &DecodedArt, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let cr = art.content_rect;
        let cw = (cr.right - cr.left).max(1.0);
        let ch = (cr.bottom - cr.top).max(1.0);
        let src_aspect = cw / ch;
        let dst_aspect = (w / h.max(1.0)).max(0.01);

        let src = if src_aspect > dst_aspect {
            let keep_w = ch * dst_aspect;
            let dx = (cw - keep_w) * 0.5;
            D2D_RECT_F {
                left: cr.left + dx,
                top: cr.top,
                right: cr.right - dx,
                bottom: cr.bottom,
            }
        } else {
            let keep_h = cw / dst_aspect;
            let dy = (ch - keep_h) * 0.5;
            D2D_RECT_F {
                left: cr.left,
                top: cr.top + dy,
                right: cr.right,
                bottom: cr.bottom - dy,
            }
        };
        self.draw_rounded_bitmap_raw(&art.bitmap, x, y, w, h, r, Some(src), 1.0);
    }

    /// Decodes raw PNG/JPEG/WebP album artwork bytes straight into a GPU ID2D1Bitmap,
    /// auto-trims YouTube/Shorts black letterbox/pillarbox bars, and pre-builds a 5KB blurred backdrop!
    pub fn decode_art(&self, bytes: &[u8]) -> Option<DecodedArt> {
        unsafe {
            let stream = self.wic.CreateStream().ok()?;
            stream.InitializeFromMemory(bytes).ok()?;
            let decoder = self
                .wic
                .CreateDecoderFromStream(
                    &stream,
                    std::ptr::null(),
                    WICDecodeMetadataCacheOnDemand,
                )
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let converter = self.wic.CreateFormatConverter().ok()?;
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeMedianCut,
                )
                .ok()?;

            let mut w = 0u32;
            let mut h = 0u32;
            let _ = converter.GetSize(&mut w, &mut h);
            if w == 0 || h == 0 || w > 2048 || h > 2048 {
                return None;
            }
            let mut content_rect = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: w as f32,
                bottom: h as f32,
            };
            let mut tint = Rgba::u8(56, 189, 248, 1.0);
            let mut backdrop: Option<ID2D1Bitmap> = None;

            {
                let stride = w * 4;
                let mut pixels = vec![0u8; (stride * h) as usize];
                if converter.CopyPixels(std::ptr::null(), stride, &mut pixels).is_ok() {
                    let (l, t, r, b) = detect_content_bounds(&pixels, w, h);
                    content_rect = D2D_RECT_F {
                        left: l as f32,
                        top: t as f32,
                        right: r as f32,
                        bottom: b as f32,
                    };
                    tint = sample_average_tint(&pixels, w, h, l, t, r, b);

                    // Build tiny 56x32 pre-blurred, saturated GPU backdrop bitmap (~7 KB VRAM, 0% runtime CPU!)
                    const BW: u32 = 56;
                    const BH: u32 = 32;
                    let blurred = build_blurred_backdrop(&pixels, w, h, l, t, r, b, BW, BH);
                    let props = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        ..Default::default()
                    };
                    if let Ok(bg_bmp) = self.dc.CreateBitmap(
                        windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                            width: BW,
                            height: BH,
                        },
                        Some(blurred.as_ptr() as *const _),
                        BW * 4,
                        &props,
                    ) {
                        backdrop = Some(bg_bmp.into());
                    }
                }
            }

            let bitmap = self.dc.CreateBitmapFromWicBitmap(&converter, None).ok()?;
            Some(DecodedArt {
                bitmap: bitmap.into(),
                backdrop,
                content_rect,
                tint,
            })
        }
    }

    fn get_text_format(
        &mut self,
        family: &str,
        size: f32,
        weight: u16,
        align: TextAlign,
        wrap: bool,
    ) -> Option<IDWriteTextFormat> {
        let key = TextFormatKey {
            family: family.to_string(),
            size_tenths: (size * 10.0).round() as u32,
            weight,
            align,
            wrap,
        };
        if let Some(fmt) = self.format_cache.get(&key) {
            return Some(fmt.clone());
        }
        if self.format_cache.len() > 64 {
            self.format_cache.clear();
        }

        let fam_trimmed = if family.trim().is_empty() {
            "Segoe UI Variable Text"
        } else {
            family.trim()
        };
        let wide_family = to_wide(fam_trimmed);
        let wide_locale = to_wide("en-US");
        let use_embedded = fam_trimmed.eq_ignore_ascii_case("Inter")
            || fam_trimmed.eq_ignore_ascii_case("Plus Jakarta Sans");
        if use_embedded {
            self.ensure_embedded_fonts();
        }

        unsafe {
            let font_col = if use_embedded {
                self.custom_fonts.as_ref()
            } else {
                None
            };
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    PCWSTR(wide_family.as_ptr()),
                    font_col,
                    DWRITE_FONT_WEIGHT(weight.clamp(100, 900) as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size.max(8.0),
                    PCWSTR(wide_locale.as_ptr()),
                )
                .ok()?;

            let ta = match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let _ = fmt.SetTextAlignment(ta);
            let _ = fmt.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            });
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });

            if !wrap {
                if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                    let trim = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = fmt.SetTrimming(&trim, &ellipsis);
                }
            }

            self.format_cache.insert(key, fmt.clone());
            Some(fmt)
        }
    }

    pub fn measure_text_width(&mut self, text: &str, family: &str, size: f32, weight: u16) -> f32 {
        let Some(fmt) = self.get_text_format(family, size, weight, TextAlign::Left, false) else {
            return text.len() as f32 * size * 0.55;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout): Result<IDWriteTextLayout, _> =
                self.dwrite.CreateTextLayout(&wide, &fmt, 2000.0, 100.0)
            else {
                return text.len() as f32 * size * 0.55;
            };
            let mut metrics = Default::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                return metrics.widthIncludingTrailingWhitespace;
            }
        }
        text.len() as f32 * size * 0.55
    }

    /// Draws an authentic Apple Liquid Glass circular button with vertical refraction gradient,
    /// luminous top-lit specular glass bevel, and smooth hover/active glow.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glass_circle_btn(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        hovered: bool,
        active: bool,
        primary: bool,
        accent: Rgba,
    ) {
        let ell = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        let (top_col, mid_col, bot_col, rim_top, rim_bot) = if primary {
            let h: f32 = if hovered { 0.09 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, (0.38f32 + h).min(0.55)),
                Rgba::new(
                    0.75 + accent.r * 0.25,
                    0.75 + accent.g * 0.25,
                    0.75 + accent.b * 0.25,
                    0.22 + h * 0.6,
                ),
                Rgba::new(1.0, 1.0, 1.0, 0.14 + h * 0.5),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.82 } else { 0.68 }),
                Rgba::new(1.0, 1.0, 1.0, 0.22),
            )
        } else if active {
            let h = if hovered { 0.08 } else { 0.0 };
            (
                accent.with_alpha(0.38 + h),
                accent.with_alpha(0.24 + h),
                accent.with_alpha(0.16 + h),
                accent.with_alpha(0.88),
                Rgba::new(1.0, 1.0, 1.0, 0.28),
            )
        } else {
            let h = if hovered { 0.11 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, 0.22 + h),
                Rgba::new(1.0, 1.0, 1.0, 0.11 + h * 0.7),
                Rgba::new(1.0, 1.0, 1.0, 0.06 + h * 0.5),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.52 } else { 0.34 }),
                Rgba::new(1.0, 1.0, 1.0, 0.10),
            )
        };

        unsafe {
            let fill_stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: top_col.to_d2d() },
                D2D1_GRADIENT_STOP { position: 0.48, color: mid_col.to_d2d() },
                D2D1_GRADIENT_STOP { position: 1.0, color: bot_col.to_d2d() },
            ];
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                &fill_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x: cx, y: cy - r },
                    endPoint: D2D_POINT_2F { x: cx, y: cy + r },
                };
                if let Ok(brush) = self.dc.CreateLinearGradientBrush(&props, None, &sc) {
                    self.dc.FillEllipse(&ell, &brush);
                }
            }

            // Crisp top-lit Liquid Glass specular rim
            let rim_stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: rim_top.to_d2d() },
                D2D1_GRADIENT_STOP { position: 0.52, color: rim_bot.to_d2d() },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: Rgba::new(1.0, 1.0, 1.0, if primary { 0.38 } else { 0.22 }).to_d2d(),
                },
            ];
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                &rim_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x: cx, y: cy - r },
                    endPoint: D2D_POINT_2F { x: cx, y: cy + r },
                };
                if let Ok(brush) = self.dc.CreateLinearGradientBrush(&props, None, &sc) {
                    let rim_ell = D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy },
                        radiusX: (r - 0.55).max(1.0),
                        radiusY: (r - 0.55).max(1.0),
                    };
                    self.dc.DrawEllipse(&rim_ell, &brush, if primary { 1.25 } else { 1.0 }, None);
                }
            }
        }
    }

    /// Draws an authentic Apple Liquid Glass pill/badge surface with vertical sheen & specular rim.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glass_pill_btn(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rad: f32,
        hovered: bool,
        active: bool,
        accent: Rgba,
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        let (top_col, bot_col, rim_top, rim_bot) = if active {
            let hv = if hovered { 0.08 } else { 0.0 };
            (
                accent.with_alpha(0.32 + hv),
                accent.with_alpha(0.14 + hv),
                accent.with_alpha(0.72),
                Rgba::new(1.0, 1.0, 1.0, 0.18),
            )
        } else {
            let hv = if hovered { 0.10 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, 0.18 + hv),
                Rgba::new(1.0, 1.0, 1.0, 0.07 + hv * 0.6),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.44 } else { 0.28 }),
                Rgba::new(1.0, 1.0, 1.0, 0.10),
            )
        };
        unsafe {
            let fill_stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: top_col.to_d2d() },
                D2D1_GRADIENT_STOP { position: 1.0, color: bot_col.to_d2d() },
            ];
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                &fill_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x, y },
                    endPoint: D2D_POINT_2F { x, y: y + h },
                };
                if let Ok(brush) = self.dc.CreateLinearGradientBrush(&props, None, &sc) {
                    self.dc.FillRoundedRectangle(&rr, &brush);
                }
            }
            let rim_stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: rim_top.to_d2d() },
                D2D1_GRADIENT_STOP { position: 0.55, color: rim_bot.to_d2d() },
                D2D1_GRADIENT_STOP { position: 1.0, color: Rgba::new(1.0, 1.0, 1.0, 0.18).to_d2d() },
            ];
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                &rim_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x, y },
                    endPoint: D2D_POINT_2F { x, y: y + h },
                };
                if let Ok(brush) = self.dc.CreateLinearGradientBrush(&props, None, &sc) {
                    let inner_rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: x + 0.5,
                            top: y + 0.5,
                            right: x + w - 0.5,
                            bottom: y + h - 0.5,
                        },
                        radiusX: (rad - 0.5).max(1.0),
                        radiusY: (rad - 0.5).max(1.0),
                    };
                    self.dc.DrawRoundedRectangle(&inner_rr, &brush, 1.0, None);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        family: &str,
        size: f32,
        weight: u16,
        color: Rgba,
        align: TextAlign,
        crisp_shadow: bool,
    ) {
        if text.is_empty() || w <= 1.0 || h <= 1.0 || color.a <= 0.001 {
            return;
        }
        let Some(fmt) = self.get_text_format(family, size, weight, align, false) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            // Pixel-snap text origin for razor-sharp DirectWrite glyph edges
            let sx = x.round();
            let sy = y.round();
            if crisp_shadow {
                self.set_brush(Rgba::new(0.0, 0.0, 0.0, 0.54 * color.a));
                let shadow_rect = D2D_RECT_F {
                    left: sx,
                    top: sy + 0.85,
                    right: sx + w,
                    bottom: sy + h + 0.85,
                };
                self.dc.DrawText(
                    &wide,
                    &fmt,
                    &shadow_rect,
                    &self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
                );
            }
            self.set_brush(color);
            let rect = D2D_RECT_F {
                left: sx,
                top: sy,
                right: sx + w,
                bottom: sy + h,
            };
            self.dc.DrawText(
                &wide,
                &fmt,
                &rect,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

fn windows_numerics_identity() -> windows::Foundation::Numerics::Matrix3x2 {
    windows::Foundation::Numerics::Matrix3x2 {
        M11: 1.0,
        M12: 0.0,
        M21: 0.0,
        M22: 1.0,
        M31: 0.0,
        M32: 0.0,
    }
}

/// Automatically trims black letterbox (top/bottom) and pillarbox (left/right) bars
/// from YouTube 4:3/16:9 and YouTube Shorts thumbnails while protecting dark album covers.
fn detect_content_bounds(pixels: &[u8], w: u32, h: u32) -> (u32, u32, u32, u32) {
    if w < 16 || h < 16 {
        return (0, 0, w, h);
    }

    let is_dark = |x: u32, y: u32| -> bool {
        let idx = ((y * w + x) * 4) as usize;
        if idx + 2 >= pixels.len() {
            return true;
        }
        pixels[idx] < 16 && pixels[idx + 1] < 16 && pixels[idx + 2] < 16
    };

    let row_is_bar = |y: u32| -> bool {
        let step = (w / 32).max(1);
        let mut dark = 0u32;
        let mut total = 0u32;
        let mut x = 0;
        while x < w {
            if is_dark(x, y) {
                dark += 1;
            }
            total += 1;
            x += step;
        }
        total > 0 && (dark * 100 / total) >= 92
    };

    let col_is_bar = |x: u32| -> bool {
        let step = (h / 32).max(1);
        let mut dark = 0u32;
        let mut total = 0u32;
        let mut y = 0;
        while y < h {
            if is_dark(x, y) {
                dark += 1;
            }
            total += 1;
            y += step;
        }
        total > 0 && (dark * 100 / total) >= 92
    };

    let mut top = 0u32;
    while top < h / 2 && row_is_bar(top) {
        top += 1;
    }
    let mut bottom = h;
    while bottom > h / 2 && bottom > top + 1 && row_is_bar(bottom - 1) {
        bottom -= 1;
    }

    let mut left = 0u32;
    while left < w / 2 && col_is_bar(left) {
        left += 1;
    }
    let mut right = w;
    while right > w / 2 && right > left + 1 && col_is_bar(right - 1) {
        right -= 1;
    }

    // Safety fallback if the artwork itself is pitch-black
    if right.saturating_sub(left) < w / 4 || bottom.saturating_sub(top) < h / 4 {
        return (0, 0, w, h);
    }
    (left, top, right, bottom)
}

/// Builds a tiny pre-blurred & slightly saturated PBGRA backdrop texture for buttery 240Hz glass bleed.
#[allow(clippy::too_many_arguments)]
fn build_blurred_backdrop(
    pixels: &[u8],
    w: u32,
    h: u32,
    l: u32,
    t: u32,
    r: u32,
    b: u32,
    bw: u32,
    bh: u32,
) -> Vec<u8> {
    let cw = (r.saturating_sub(l)).max(1);
    let ch = (b.saturating_sub(t)).max(1);

    // 1. Cover-crop downsample from trimmed content bounds into (bw x bh)
    let src_aspect = cw as f32 / ch as f32;
    let dst_aspect = bw as f32 / bh as f32;
    let (sl, st, sw, sh) = if src_aspect > dst_aspect {
        let keep_w = ch as f32 * dst_aspect;
        (l as f32 + (cw as f32 - keep_w) * 0.5, t as f32, keep_w, ch as f32)
    } else {
        let keep_h = cw as f32 / dst_aspect;
        (l as f32, t as f32 + (ch as f32 - keep_h) * 0.5, cw as f32, keep_h)
    };

    let mut buf = vec![0u8; (bw * bh * 4) as usize];
    for dy in 0..bh {
        let sy = (st + ((dy as f32 + 0.5) / bh as f32) * sh).clamp(0.0, (h - 1) as f32) as u32;
        for dx in 0..bw {
            let sx = (sl + ((dx as f32 + 0.5) / bw as f32) * sw).clamp(0.0, (w - 1) as f32) as u32;
            let si = ((sy * w + sx) * 4) as usize;
            let di = ((dy * bw + dx) * 4) as usize;
            if si + 3 < pixels.len() {
                buf[di] = pixels[si];
                buf[di + 1] = pixels[si + 1];
                buf[di + 2] = pixels[si + 2];
                buf[di + 3] = 255;
            }
        }
    }

    // 2. Two-pass separable box blur (radius 3) -> ultra-smooth frosted glass aesthetic
    let mut tmp = vec![0u8; buf.len()];
    for _ in 0..2 {
        // Horizontal
        for y in 0..bh {
            for x in 0..bw {
                let mut sb = 0u32;
                let mut sg = 0u32;
                let mut sr = 0u32;
                let mut cnt = 0u32;
                let x0 = x.saturating_sub(3);
                let x1 = (x + 3).min(bw - 1);
                for kx in x0..=x1 {
                    let i = ((y * bw + kx) * 4) as usize;
                    sb += buf[i] as u32;
                    sg += buf[i + 1] as u32;
                    sr += buf[i + 2] as u32;
                    cnt += 1;
                }
                let o = ((y * bw + x) * 4) as usize;
                tmp[o] = (sb / cnt) as u8;
                tmp[o + 1] = (sg / cnt) as u8;
                tmp[o + 2] = (sr / cnt) as u8;
                tmp[o + 3] = 255;
            }
        }
        // Vertical
        for y in 0..bh {
            let y0 = y.saturating_sub(3);
            let y1 = (y + 3).min(bh - 1);
            for x in 0..bw {
                let mut sb = 0u32;
                let mut sg = 0u32;
                let mut sr = 0u32;
                let mut cnt = 0u32;
                for ky in y0..=y1 {
                    let i = ((ky * bw + x) * 4) as usize;
                    sb += tmp[i] as u32;
                    sg += tmp[i + 1] as u32;
                    sr += tmp[i + 2] as u32;
                    cnt += 1;
                }
                let o = ((y * bw + x) * 4) as usize;
                buf[o] = (sb / cnt) as u8;
                buf[o + 1] = (sg / cnt) as u8;
                buf[o + 2] = (sr / cnt) as u8;
                buf[o + 3] = 255;
            }
        }
    }

    // 3. Gentle saturation boost (1.35x) so music video colors glow richly behind frosted glass
    for px in buf.as_chunks_mut::<4>().0 {
        let b = px[0] as f32;
        let g = px[1] as f32;
        let r = px[2] as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        px[0] = (luma + (b - luma) * 1.35).clamp(0.0, 255.0) as u8;
        px[1] = (luma + (g - luma) * 1.35).clamp(0.0, 255.0) as u8;
        px[2] = (luma + (r - luma) * 1.35).clamp(0.0, 255.0) as u8;
        px[3] = 255;
    }

    buf
}

fn sample_average_tint(
    pixels: &[u8],
    w: u32,
    _h: u32,
    l: u32,
    t: u32,
    r: u32,
    b: u32,
) -> Rgba {
    let cw = (r.saturating_sub(l)).max(1);
    let ch = (b.saturating_sub(t)).max(1);
    let step_x = (cw / 12).max(1);
    let step_y = (ch / 12).max(1);
    let mut r_sum = 0u64;
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;
    let mut count = 0u64;
    let mut y = t;
    while y < b {
        let mut x = l;
        while x < r {
            let idx = ((y * w + x) * 4) as usize;
            if idx + 3 < pixels.len() {
                b_sum += pixels[idx] as u64;
                g_sum += pixels[idx + 1] as u64;
                r_sum += pixels[idx + 2] as u64;
                count += 1;
            }
            x += step_x;
        }
        y += step_y;
    }
    if count == 0 {
        return Rgba::u8(56, 189, 248, 1.0);
    }
    Rgba::new(
        (r_sum as f32 / count as f32) / 255.0,
        (g_sum as f32 / count as f32) / 255.0,
        (b_sum as f32 / count as f32) / 255.0,
        1.0,
    )
}

fn load_embedded_fonts(
    dwrite: &IDWriteFactory,
) -> (
    Option<IDWriteInMemoryFontFileLoader>,
    Option<IDWriteFontCollection>,
) {
    unsafe {
        let Ok(factory5): Result<IDWriteFactory5, _> = dwrite.cast() else {
            return (None, None);
        };
        let Ok(loader) = factory5.CreateInMemoryFontFileLoader() else {
            return (None, None);
        };
        if factory5.RegisterFontFileLoader(&loader).is_err() {
            return (None, None);
        }
        let Ok(builder) = factory5.CreateFontSetBuilder() else {
            return (Some(loader), None);
        };
        for bytes in [FONT_INTER, FONT_JAKARTA] {
            if let Ok(ff) = loader.CreateInMemoryFontFileReference(
                &factory5,
                bytes.as_ptr() as *const _,
                bytes.len() as u32,
                None,
            ) {
                let _ = builder.AddFontFile(&ff);
            }
        }
        let Ok(font_set) = builder.CreateFontSet() else {
            return (Some(loader), None);
        };
        let Ok(col1) = factory5.CreateFontCollectionFromFontSet(&font_set) else {
            return (Some(loader), None);
        };
        let col: Option<IDWriteFontCollection> = col1.cast().ok();
        (Some(loader), col)
    }
}

#[allow(dead_code)]
pub fn rect_size(r: RECT) -> (u32, u32) {
    ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32)
}
