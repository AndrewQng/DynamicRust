use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};
use crate::zodiac::Material;
use std::cell::RefCell;
use std::collections::HashMap;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pixmap, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

static FONT_INTER: &[u8] = include_bytes!("../../fonts/Inter.ttf");
static FONT_JAKARTA: &[u8] = include_bytes!("../../fonts/PlusJakartaSans.ttf");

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

    #[allow(dead_code)]
    pub fn rgb_key(self) -> u32 {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u32;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u32;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u32;
        (r << 16) | (g << 8) | b
    }

    fn to_skia(self) -> Color {
        Color::from_rgba(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
            self.a.clamp(0.0, 1.0),
        )
        .unwrap_or(Color::TRANSPARENT)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

pub struct DecodedArt {
    art_pixmap: Pixmap,
    backdrop_pixmap: Pixmap,
    pub tint: Rgba,
    pub is_placeholder_icon: bool,
}

pub struct NativeRenderer {
    pixmap: RefCell<Pixmap>,
    scale: f32,
    clip_stack: RefCell<Vec<Mask>>,
    font_system: FontSystem,
    swash_cache: SwashCache,
    width_cache: HashMap<(String, String, u32, u16), f32>,
    bgra_scratch: Vec<u8>,
}

impl NativeRenderer {
    pub fn new(phys_w: u32, phys_h: u32, dpi: f32) -> Result<Self, String> {
        let w = phys_w.max(1);
        let h = phys_h.max(1);
        let pixmap = Pixmap::new(w, h).ok_or_else(|| "Failed to allocate pixmap".to_string())?;
        let mut font_system = FontSystem::new();
        font_system.db_mut().load_font_data(FONT_INTER.to_vec());
        font_system.db_mut().load_font_data(FONT_JAKARTA.to_vec());

        Ok(Self {
            pixmap: RefCell::new(pixmap),
            scale: (dpi / 96.0).max(1.0),
            clip_stack: RefCell::new(Vec::with_capacity(4)),
            font_system,
            swash_cache: SwashCache::new(),
            width_cache: HashMap::with_capacity(128),
            bgra_scratch: Vec::with_capacity((w * h * 4) as usize),
        })
    }

    pub fn resize(&mut self, phys_w: u32, phys_h: u32, dpi: f32) {
        let w = phys_w.max(1);
        let h = phys_h.max(1);
        self.scale = (dpi / 96.0).max(1.0);
        let need_resize = {
            let pm = self.pixmap.borrow();
            pm.width() != w || pm.height() != h
        };
        if need_resize {
            if let Some(pm) = Pixmap::new(w, h) {
                *self.pixmap.borrow_mut() = pm;
            }
            self.clip_stack.borrow_mut().clear();
        }
    }

    pub fn size(&self) -> (u32, u32) {
        let pm = self.pixmap.borrow();
        (pm.width(), pm.height())
    }

    /// Returns premultiplied BGRA8888 bytes (`B, G, R, A` in memory — native format for both
    /// Wayland `wl_shm::Format::Argb8888` and X11 32-bit TrueColor `PutImage`).
    pub fn as_bgra_premul(&mut self) -> &[u8] {
        let pm = self.pixmap.borrow();
        let src = pm.data();
        self.bgra_scratch.clear();
        self.bgra_scratch.resize(src.len(), 0);
        for (dst_px, src_px) in self
            .bgra_scratch
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0.iter())
        {
            dst_px[0] = src_px[2]; // B
            dst_px[1] = src_px[1]; // G
            dst_px[2] = src_px[0]; // R
            dst_px[3] = src_px[3]; // A
        }
        &self.bgra_scratch
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_backdrop(
        &mut self,
        _x: f32,
        _y: f32,
        _w: f32,
        _h: f32,
        _r: f32,
        _preset: &str,
        _opacity: f32,
    ) {
        // Compositor-level blur on Linux is handled via Wayland KDE blur / Hyprland layerrule.
    }

    pub fn trim_transient_caches(&mut self) {
        if self.width_cache.len() > 256 {
            self.width_cache.clear();
        }
    }

    pub fn trim_gpu_memory(&mut self) {
        self.width_cache.clear();
        self.width_cache.shrink_to_fit();
    }

    pub fn begin_frame(&self, _sharpness: &str) {
        self.pixmap.borrow_mut().fill(Color::TRANSPARENT);
        self.clip_stack.borrow_mut().clear();
    }

    pub fn end_frame_dirty(
        &mut self,
        _vsync: bool,
        _dip_x: f32,
        _dip_y: f32,
        _dip_w: f32,
        _dip_h: f32,
    ) {
        // Presentation is driven by the Wayland / X11 host loop via `as_bgra_premul()`.
    }

    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    fn active_clip(&self) -> Option<Mask> {
        self.clip_stack.borrow().last().cloned()
    }

    fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        if rad <= 0.01 {
            return Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
        }
        let k = rad * 0.5522848;
        let mut pb = PathBuilder::new();
        pb.move_to(x + rad, y);
        pb.line_to(x + w - rad, y);
        pb.cubic_to(x + w - rad + k, y, x + w, y + rad - k, x + w, y + rad);
        pb.line_to(x + w, y + h - rad);
        pb.cubic_to(
            x + w,
            y + h - rad + k,
            x + w - rad + k,
            y + h,
            x + w - rad,
            y + h,
        );
        pb.line_to(x + rad, y + h);
        pb.cubic_to(x + rad - k, y + h, x, y + h - rad + k, x, y + h - rad);
        pb.line_to(x, y + rad);
        pb.cubic_to(x, y + rad - k, x + rad - k, y, x + rad, y);
        pb.close();
        pb.finish()
    }

    pub fn fill_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba) {
        if color.a <= 0.001 {
            return;
        }
        let Some(path) = Self::rounded_rect_path(x, y, w, h, r) else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color.to_skia());
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .fill_path(&path, &paint, FillRule::Winding, tf, clip.as_ref());
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_rounded_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke_w: f32,
        color: Rgba,
    ) {
        if color.a <= 0.001 || stroke_w <= 0.0 {
            return;
        }
        let Some(path) = Self::rounded_rect_path(x, y, w, h, r) else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color.to_skia());
        let stroke = Stroke {
            width: stroke_w,
            ..Default::default()
        };
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .stroke_path(&path, &paint, &stroke, tf, clip.as_ref());
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Rgba) {
        if r <= 0.0 || color.a <= 0.001 {
            return;
        }
        let Some(path) = PathBuilder::from_circle(cx, cy, r) else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color.to_skia());
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .fill_path(&path, &paint, FillRule::Winding, tf, clip.as_ref());
    }

    pub fn draw_circle(&self, cx: f32, cy: f32, r: f32, stroke_w: f32, color: Rgba) {
        if r <= 0.0 || color.a <= 0.001 {
            return;
        }
        let Some(path) = PathBuilder::from_circle(cx, cy, r) else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color.to_skia());
        let stroke = Stroke {
            width: stroke_w,
            ..Default::default()
        };
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .stroke_path(&path, &paint, &stroke, tf, clip.as_ref());
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke_w: f32,
        color: Rgba,
    ) {
        if color.a <= 0.001 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(x1, y1);
        pb.line_to(x2, y2);
        let Some(path) = pb.finish() else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color.to_skia());
        let stroke = Stroke {
            width: stroke_w,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .stroke_path(&path, &paint, &stroke, tf, clip.as_ref());
    }

    /// Rounded rect filled with a vertical top → mid (55%) → bottom gradient.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_rounded_rect_vgradient(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stops: [Rgba; 3],
        opacity: f32,
    ) {
        if opacity <= 0.001 {
            return;
        }
        let Some(path) = Self::rounded_rect_path(x, y, w, h, r) else {
            return;
        };
        let op = opacity.clamp(0.0, 1.0);
        let c = |v: Rgba| Rgba::new(v.r, v.g, v.b, v.a * op).to_skia();
        let Some(shader) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y + h),
            vec![
                GradientStop::new(0.0, c(stops[0])),
                GradientStop::new(0.55, c(stops[1])),
                GradientStop::new(1.0, c(stops[2])),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Default::default()
        };
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .fill_path(&path, &paint, FillRule::Winding, tf, clip.as_ref());
    }

    /// Strokes a zodiac glyph (24 × 24 design box) into a `size` × `size` square at (`x`, `y`).
    #[allow(clippy::too_many_arguments)]
    pub fn stroke_glyph(
        &self,
        _key: &'static str,
        glyph: &[crate::zodiac::G],
        x: f32,
        y: f32,
        size: f32,
        stroke_w: f32,
        color: Rgba,
    ) {
        use crate::zodiac::PathOp;
        if size <= 0.0 || color.a <= 0.001 {
            return;
        }
        let k = size / 24.0;
        let p = |px: f32, py: f32| (x + px * k, y + py * k);
        let mut pb = PathBuilder::new();
        for op in crate::zodiac::glyph_ops(glyph) {
            match op {
                PathOp::Move(a, b) => {
                    let (a, b) = p(a, b);
                    pb.move_to(a, b);
                }
                PathOp::Line(a, b) => {
                    let (a, b) = p(a, b);
                    pb.line_to(a, b);
                }
                PathOp::Cubic(a, b, c, d, e, f) => {
                    let (a, b) = p(a, b);
                    let (c, d) = p(c, d);
                    let (e, f) = p(e, f);
                    pb.cubic_to(a, b, c, d, e, f);
                }
                PathOp::Close => pb.close(),
            }
        }
        let Some(path) = pb.finish() else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color.to_skia());
        let stroke = Stroke {
            width: stroke_w,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .stroke_path(&path, &paint, &stroke, tf, clip.as_ref());
    }

    pub fn fill_triangle(&self, p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), color: Rgba) {
        if color.a <= 0.001 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(p1.0, p1.1);
        pb.line_to(p2.0, p2.1);
        pb.line_to(p3.0, p3.1);
        pb.close();
        let Some(path) = pb.finish() else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color.to_skia());
        let tf = self.transform();
        let clip = self.active_clip();
        self.pixmap
            .borrow_mut()
            .fill_path(&path, &paint, FillRule::Winding, tf, clip.as_ref());
    }

    pub fn push_rect_clip(&self, x: f32, y: f32, w: f32, h: f32) {
        let (pw, ph) = self.size();
        let mut stack = self.clip_stack.borrow_mut();
        let mut mask = match stack.last() {
            Some(prev) => prev.clone(),
            None => {
                let Some(mut m) = Mask::new(pw, ph) else {
                    return;
                };
                if let Some(full) = Rect::from_xywh(0.0, 0.0, pw as f32, ph as f32) {
                    m.fill_path(
                        &PathBuilder::from_rect(full),
                        FillRule::Winding,
                        false,
                        Transform::identity(),
                    );
                }
                m
            }
        };
        if let Some(rect) = Rect::from_xywh(
            x * self.scale,
            y * self.scale,
            (w * self.scale).max(1.0),
            (h * self.scale).max(1.0),
        ) {
            mask.intersect_path(
                &PathBuilder::from_rect(rect),
                FillRule::Winding,
                false,
                Transform::identity(),
            );
        }
        stack.push(mask);
    }

    pub fn pop_rect_clip(&self) {
        self.clip_stack.borrow_mut().pop();
    }

    fn make_rounded_mask(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Mask> {
        let (pw, ph) = self.size();
        let path = Self::rounded_rect_path(
            x * self.scale,
            y * self.scale,
            w * self.scale,
            h * self.scale,
            r * self.scale,
        )?;
        let mut mask = Mask::new(pw, ph)?;
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        Some(mask)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_liquid_capsule(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        preset: &str,
        sign: Option<&str>,
        glass_alpha: f32,
        specular: f32,
        shadow_intensity: f32,
        is_studio: bool,
        ambient_art: Option<&DecodedArt>,
        ambient_opacity: f32,
    ) {
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let tf = self.transform();

        // 1. Soft multi-layer drop shadow
        let sh = shadow_intensity.clamp(0.0, 1.0);
        if sh > 0.005 {
            for i in 0..6 {
                let t = (i as f32 + 0.5) / 6.0;
                let inv = 1.0 - t;
                let spread_x = inv * 9.0;
                let spread_top = inv * 5.0;
                let spread_bot = inv * 10.5;
                let y_off = inv * 5.8 + 1.0;
                let layer_a = sh * (0.018 + 0.095 * t * t);
                self.fill_rounded_rect(
                    x - spread_x,
                    y - spread_top + y_off,
                    w + spread_x * 2.0,
                    h + spread_top + spread_bot,
                    rad + spread_x * 0.75,
                    Rgba::new(0.0, 0.0, 0.0, layer_a),
                );
            }
        }

        // 2. Base Liquid Glass body tinted by album artwork
        let Some(body_path) = Self::rounded_rect_path(x, y, w, h, rad) else {
            return;
        };
        let a_base = if is_studio {
            (glass_alpha + 0.34).clamp(0.68, 0.94)
        } else {
            match preset {
                "crystal" => (glass_alpha + 0.16).clamp(0.60, 0.85),
                "frosted" => (glass_alpha + 0.24).clamp(0.58, 0.92),
                "smoked" => (glass_alpha + 0.30).clamp(0.64, 0.94),
                _ => (glass_alpha + 0.20).clamp(0.54, 0.90),
            }
        };
        let art_on = ambient_art.is_some() && ambient_opacity > 0.02;
        let zodiac = sign.and_then(crate::zodiac::theme).map(|(_, z)| z);
        let material = Material::from_preset(preset);
        let art_rgb = ambient_art
            .filter(|_| art_on)
            .map(|a| (a.tint.r, a.tint.g, a.tint.b));
        let (tint, top_c, bot_c) = if let Some(z) = zodiac {
            // Zodiac glass: sign-colored body; album art only leaks in lightly.
            let g = crate::zodiac::blended_glow(z, art_rgb);
            let top = crate::zodiac::lerp(z.top, g, 0.22);
            let bot = crate::zodiac::lerp(z.mid, g, 0.10);
            (
                Rgba::new(g.0, g.1, g.2, 1.0),
                Rgba::new(top.0, top.1, top.2, a_base),
                Rgba::new(bot.0, bot.1, bot.2, (a_base + 0.06).min(0.96)),
            )
        } else {
            let tint = ambient_art
                .map(|a| a.tint)
                .unwrap_or(Rgba::new(0.18, 0.24, 0.32, 1.0));
            let t_mix = if art_on {
                (0.28 * ambient_opacity).clamp(0.0, 0.38)
            } else {
                0.0
            };
            (
                tint,
                Rgba::new(
                    0.09 * (1.0 - t_mix) + tint.r * t_mix,
                    0.10 * (1.0 - t_mix) + tint.g * t_mix,
                    0.13 * (1.0 - t_mix) + tint.b * t_mix,
                    a_base,
                ),
                Rgba::new(
                    0.04 * (1.0 - t_mix) + tint.r * t_mix * 0.65,
                    0.05 * (1.0 - t_mix) + tint.g * t_mix * 0.65,
                    0.07 * (1.0 - t_mix) + tint.b * t_mix * 0.65,
                    (a_base + 0.06).min(0.96),
                ),
            )
        };
        // Liquid keeps its two-stop body; a sign on the other materials follows their recipes.
        let sign_glass = zodiac
            .filter(|_| material != Material::Liquid)
            .map(|z| crate::zodiac::sign_glass(z, material, art_rgb, glass_alpha, false, is_studio));
        let stops = match &sign_glass {
            Some(g) => {
                let c = |((r, g, b), a): (crate::zodiac::Rgb, f32)| Rgba::new(r, g, b, a).to_skia();
                let (mid_from, mid_to) = match material {
                    Material::Crystal => (0.22, 0.78),
                    _ => (0.55, 0.55),
                };
                vec![
                    GradientStop::new(0.0, c(g.stops[0])),
                    GradientStop::new(mid_from, c(g.stops[1])),
                    GradientStop::new(mid_to, c(g.stops[1])),
                    GradientStop::new(1.0, c(g.stops[2])),
                ]
            }
            None => vec![
                GradientStop::new(0.0, top_c.to_skia()),
                GradientStop::new(1.0, bot_c.to_skia()),
            ],
        };
        if let Some(grad) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y + h),
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let paint = Paint {
                shader: grad,
                anti_alias: true,
                ..Default::default()
            };
            self.pixmap
                .borrow_mut()
                .fill_path(&body_path, &paint, FillRule::Winding, tf, None);
        }

        // 3. Ambient blurred album-art glass wash clipped strictly inside capsule
        let cap_mask = self.make_rounded_mask(x, y, w, h, rad);
        if let (Some(art), Some(ref mask)) = (ambient_art, &cap_mask) {
            if ambient_opacity > 0.02 {
                let bp = &art.backdrop_pixmap;
                let sx = (w * self.scale) / bp.width().max(1) as f32;
                let sy = (h * self.scale) / bp.height().max(1) as f32;
                let cover_s = sx.max(sy);
                let draw_w = bp.width() as f32 * cover_s;
                let draw_h = bp.height() as f32 * cover_s;
                let ox = x * self.scale + (w * self.scale - draw_w) * 0.5;
                let oy = y * self.scale + (h * self.scale - draw_h) * 0.5;
                let art_op = if zodiac.is_some() {
                    (crate::zodiac::ART_MIX * 0.5 * ambient_opacity).clamp(0.0, 0.18)
                } else {
                    (0.28 * ambient_opacity).clamp(0.0, 0.36)
                };
                let pm_paint = tiny_skia::PixmapPaint {
                    opacity: art_op,
                    quality: tiny_skia::FilterQuality::Bilinear,
                    ..Default::default()
                };
                self.pixmap.borrow_mut().draw_pixmap(
                    0,
                    0,
                    bp.as_ref(),
                    &pm_paint,
                    Transform::from_scale(cover_s, cover_s).post_translate(ox, oy),
                    Some(mask),
                );
            }
        }

        // 4. Top specular optical sheen + bottom caustic
        let spec = specular.clamp(0.0, 1.0);
        if spec > 0.01 {
            if let Some(ref mask) = cap_mask {
                if let Some(sheen) = LinearGradient::new(
                    Point::from_xy(x, y),
                    Point::from_xy(x, y + (h * 0.42).max(16.0)),
                    vec![
                        GradientStop::new(0.0, Rgba::new(1.0, 1.0, 1.0, 0.16 * spec).to_skia()),
                        GradientStop::new(0.55, Rgba::new(1.0, 1.0, 1.0, 0.03 * spec).to_skia()),
                        GradientStop::new(1.0, Rgba::new(1.0, 1.0, 1.0, 0.0).to_skia()),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    let paint = Paint {
                        shader: sheen,
                        anti_alias: true,
                        ..Default::default()
                    };
                    self.pixmap
                        .borrow_mut()
                        .fill_path(&body_path, &paint, FillRule::Winding, tf, Some(mask));
                }
                if let Some(caustic) = RadialGradient::new(
                    Point::from_xy(x + w * 0.5, y + h * 0.96),
                    Point::from_xy(x + w * 0.5, y + h * 0.96),
                    (w * 0.46).max(20.0),
                    vec![
                        GradientStop::new(
                            0.0,
                            Rgba::new(
                                0.55 + tint.r * 0.45,
                                0.60 + tint.g * 0.40,
                                0.68 + tint.b * 0.32,
                                0.16 * spec,
                            )
                            .to_skia(),
                        ),
                        GradientStop::new(1.0, Rgba::new(0.0, 0.0, 0.0, 0.0).to_skia()),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    let paint = Paint {
                        shader: caustic,
                        anti_alias: true,
                        ..Default::default()
                    };
                    self.pixmap
                        .borrow_mut()
                        .fill_path(&body_path, &paint, FillRule::Winding, tf, Some(mask));
                }
            }

            // Sign-colored outline for materials without Liquid's rim.
            if let (Some(z), Some(g)) = (zodiac, &sign_glass) {
                let (gr, gg, gb) = crate::zodiac::blended_glow(z, art_rgb);
                let width = if material == Material::Smoked { 1.6 } else { 1.15 };
                self.draw_rounded_rect(x, y, w, h, rad, width, Rgba::new(gr, gg, gb, g.rim));
            }

            // 5. Prismatic glass rim
            if let Some(rim_path) = Self::rounded_rect_path(
                x + 0.5,
                y + 0.5,
                (w - 1.0).max(1.0),
                (h - 1.0).max(1.0),
                (rad - 0.5).max(0.0),
            ) {
                if let Some(rim_grad) = LinearGradient::new(
                    Point::from_xy(x, y),
                    Point::from_xy(x + w * 0.35, y + h),
                    vec![
                        GradientStop::new(0.0, Rgba::new(1.0, 1.0, 1.0, 0.36 * spec).to_skia()),
                        GradientStop::new(0.45, Rgba::new(1.0, 1.0, 1.0, 0.10 * spec).to_skia()),
                        GradientStop::new(1.0, Rgba::new(1.0, 1.0, 1.0, 0.22 * spec).to_skia()),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    let paint = Paint {
                        shader: rim_grad,
                        anti_alias: true,
                        ..Default::default()
                    };
                    let stroke = Stroke {
                        width: 1.05,
                        ..Default::default()
                    };
                    self.pixmap
                        .borrow_mut()
                        .stroke_path(&rim_path, &paint, &stroke, tf, None);
                }
            }
        }
    }

    pub fn draw_art_cover(
        &self,
        art: &DecodedArt,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
    ) {
        let Some(mask) = self.make_rounded_mask(x, y, w, h, r) else {
            return;
        };
        let src = &art.art_pixmap;
        let sx = (w * self.scale) / src.width().max(1) as f32;
        let sy = (h * self.scale) / src.height().max(1) as f32;
        let cover_s = sx.max(sy);
        let draw_w = src.width() as f32 * cover_s;
        let draw_h = src.height() as f32 * cover_s;
        let ox = x * self.scale + (w * self.scale - draw_w) * 0.5;
        let oy = y * self.scale + (h * self.scale - draw_h) * 0.5;
        let paint = tiny_skia::PixmapPaint {
            opacity: 1.0,
            quality: tiny_skia::FilterQuality::Bilinear,
            ..Default::default()
        };
        self.pixmap.borrow_mut().draw_pixmap(
            0,
            0,
            src.as_ref(),
            &paint,
            Transform::from_scale(cover_s, cover_s).post_translate(ox, oy),
            Some(&mask),
        );
    }

    pub fn decode_art(&mut self, bytes: &[u8]) -> Option<DecodedArt> {
        let img = image::load_from_memory(bytes).ok()?;
        let rgba = img.to_rgba8();
        let (orig_w, orig_h) = rgba.dimensions();
        if orig_w == 0 || orig_h == 0 {
            return None;
        }

        // Detect transparent-corner browser placeholder logos (e.g. Chrome/Firefox favicon)
        let corner_alpha = [
            rgba.get_pixel(0, 0)[3],
            rgba.get_pixel(orig_w - 1, 0)[3],
            rgba.get_pixel(0, orig_h - 1)[3],
            rgba.get_pixel(orig_w - 1, orig_h - 1)[3],
        ];
        let is_placeholder_icon = orig_w == orig_h && corner_alpha.iter().all(|&a| a < 30);

        let resized = image::imageops::resize(
            &rgba,
            orig_w.min(160),
            orig_h.min(160),
            image::imageops::FilterType::Triangle,
        );
        let tint = extract_dominant_tint(&resized);
        let art_pixmap = rgba_image_to_pixmap(&resized)?;

        let tiny = image::imageops::resize(
            &resized,
            40,
            40,
            image::imageops::FilterType::Triangle,
        );
        let blurred = image::imageops::blur(&tiny, 2.2);
        let backdrop_pixmap = rgba_image_to_pixmap(&blurred)?;

        Some(DecodedArt {
            art_pixmap,
            backdrop_pixmap,
            tint,
            is_placeholder_icon,
        })
    }

    pub fn measure_text_width(&mut self, text: &str, family: &str, size: f32, weight: u16) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let key = (
            text.to_string(),
            family.to_string(),
            (size * 10.0).round() as u32,
            weight,
        );
        if let Some(&w) = self.width_cache.get(&key) {
            return w;
        }
        let metrics = Metrics::new(size.max(6.0), (size * 1.25).max(8.0));
        let mut buf = Buffer::new(&mut self.font_system, metrics);
        buf.set_wrap(&mut self.font_system, Wrap::None);
        buf.set_size(&mut self.font_system, Some(4096.0), Some(size * 2.0));
        let attrs = make_attrs(family, weight);
        buf.set_text(&mut self.font_system, text, attrs, Shaping::Advanced);
        buf.shape_until_scroll(&mut self.font_system, false);
        let w = buf
            .layout_runs()
            .next()
            .map(|r| r.line_w)
            .unwrap_or(0.0);
        if self.width_cache.len() > 256 {
            self.width_cache.clear();
        }
        self.width_cache.insert(key, w);
        w
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_glass_circle_btn(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        hovered: bool,
        active: bool,
        primary: bool,
        accent: Rgba,
    ) {
        let Some(path) = PathBuilder::from_circle(cx, cy, r) else {
            return;
        };
        let _ = accent;
        let (top_c, bot_c, rim_c) = if primary {
            let h: f32 = if hovered { 0.09 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, (0.38_f32 + h).min(0.55)),
                Rgba::new(1.0, 1.0, 1.0, 0.18 + h * 0.5),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.80 } else { 0.62 }),
            )
        } else if active {
            let h = if hovered { 0.08 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, 0.30 + h),
                Rgba::new(1.0, 1.0, 1.0, 0.12 + h * 0.5),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.66 } else { 0.54 }),
            )
        } else {
            let h = if hovered { 0.11 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, 0.22 + h),
                Rgba::new(1.0, 1.0, 1.0, 0.06 + h * 0.5),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.50 } else { 0.32 }),
            )
        };
        let tf = self.transform();
        let clip = self.active_clip();
        if let Some(grad) = LinearGradient::new(
            Point::from_xy(cx, cy - r),
            Point::from_xy(cx, cy + r),
            vec![
                GradientStop::new(0.0, top_c.to_skia()),
                GradientStop::new(1.0, bot_c.to_skia()),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let paint = Paint {
                shader: grad,
                anti_alias: true,
                ..Default::default()
            };
            self.pixmap
                .borrow_mut()
                .fill_path(&path, &paint, FillRule::Winding, tf, clip.as_ref());
        }
        self.draw_circle(cx, cy, (r - 0.5).max(1.0), if primary { 1.2 } else { 1.0 }, rim_c);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_glass_pill_btn(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rad: f32,
        hovered: bool,
        active: bool,
        accent: Rgba,
    ) {
        let Some(path) = Self::rounded_rect_path(x, y, w, h, rad) else {
            return;
        };
        let _ = accent;
        let (top_c, bot_c, rim_c) = if active {
            let hv = if hovered { 0.08 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, 0.28 + hv),
                Rgba::new(1.0, 1.0, 1.0, 0.13 + hv * 0.6),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.66 } else { 0.54 }),
            )
        } else {
            let hv = if hovered { 0.10 } else { 0.0 };
            (
                Rgba::new(1.0, 1.0, 1.0, 0.18 + hv),
                Rgba::new(1.0, 1.0, 1.0, 0.07 + hv * 0.6),
                Rgba::new(1.0, 1.0, 1.0, if hovered { 0.44 } else { 0.28 }),
            )
        };
        let tf = self.transform();
        let clip = self.active_clip();
        if let Some(grad) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y + h),
            vec![
                GradientStop::new(0.0, top_c.to_skia()),
                GradientStop::new(1.0, bot_c.to_skia()),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let paint = Paint {
                shader: grad,
                anti_alias: true,
                ..Default::default()
            };
            self.pixmap
                .borrow_mut()
                .fill_path(&path, &paint, FillRule::Winding, tf, clip.as_ref());
        }
        self.draw_rounded_rect(
            x + 0.5,
            y + 0.5,
            (w - 1.0).max(1.0),
            (h - 1.0).max(1.0),
            (rad - 0.5).max(1.0),
            1.0,
            rim_c,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_liquid_glass_panel(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rad: f32,
        tint: Rgba,
        specular_intensity: f32,
    ) {
        if w <= 2.0 || h <= 2.0 {
            return;
        }
        let spec = specular_intensity.clamp(0.0, 1.0);
        let Some(path) = Self::rounded_rect_path(x, y, w, h, rad) else {
            return;
        };
        let tf = self.transform();
        let clip = self.active_clip();
        if let Some(grad) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y + h),
            vec![
                GradientStop::new(
                    0.0,
                    Rgba::new(
                        0.72 + tint.r * 0.28,
                        0.76 + tint.g * 0.24,
                        0.82 + tint.b * 0.18,
                        0.15 + 0.05 * spec,
                    )
                    .to_skia(),
                ),
                GradientStop::new(
                    1.0,
                    Rgba::new(
                        0.12 + tint.r * 0.24,
                        0.14 + tint.g * 0.22,
                        0.18 + tint.b * 0.20,
                        0.16,
                    )
                    .to_skia(),
                ),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let paint = Paint {
                shader: grad,
                anti_alias: true,
                ..Default::default()
            };
            self.pixmap
                .borrow_mut()
                .fill_path(&path, &paint, FillRule::Winding, tf, clip.as_ref());
        }
        self.draw_rounded_rect(
            x + 0.5,
            y + 0.5,
            (w - 1.0).max(1.0),
            (h - 1.0).max(1.0),
            (rad - 0.5).max(1.0),
            1.0,
            Rgba::new(1.0, 1.0, 1.0, 0.22 + 0.14 * spec),
        );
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
        let scale = self.scale;
        let px_size = (size * scale).max(6.0);
        let line_h = (px_size * 1.24).max(8.0);
        let metrics = Metrics::new(px_size, line_h);
        let mut buf = Buffer::new(&mut self.font_system, metrics);
        buf.set_wrap(&mut self.font_system, Wrap::None);
        buf.set_size(&mut self.font_system, Some(4096.0), Some(line_h * 2.0));
        let attrs = make_attrs(family, weight);
        buf.set_text(&mut self.font_system, text, attrs, Shaping::Advanced);
        buf.shape_until_scroll(&mut self.font_system, false);

        let Some(run) = buf.layout_runs().next() else {
            return;
        };
        let run_w = run.line_w;
        let box_x = (x * scale).round();
        let box_y = (y * scale).round();
        let box_w = (w * scale).round();
        let box_h = (h * scale).round();

        let start_x = match align {
            TextAlign::Left => box_x,
            TextAlign::Center => box_x + ((box_w - run_w) * 0.5),
            TextAlign::Right => box_x + (box_w - run_w),
        };
        let baseline_y = box_y + ((box_h - line_h) * 0.5) + run.line_y;

        let (pw, ph) = self.size();
        let clip_x0 = box_x.max(0.0) as i32;
        let clip_y0 = box_y.max(0.0) as i32;
        let clip_x1 = (box_x + box_w).min(pw as f32) as i32;
        let clip_y1 = (box_y + box_h).min(ph as f32) as i32;

        let mut glyphs_to_draw = Vec::with_capacity(run.glyphs.len());
        for glyph in run.glyphs.iter() {
            let physical = glyph.physical((start_x, baseline_y), 1.0);
            glyphs_to_draw.push(physical);
        }

        if crisp_shadow {
            let shadow_col = Rgba::new(0.0, 0.0, 0.0, 0.52 * color.a);
            for physical in &glyphs_to_draw {
                self.blit_glyph(
                    physical,
                    0,
                    scale.round().max(1.0) as i32,
                    shadow_col,
                    (clip_x0, clip_y0, clip_x1, clip_y1),
                );
            }
        }
        for physical in &glyphs_to_draw {
            self.blit_glyph(physical, 0, 0, color, (clip_x0, clip_y0, clip_x1, clip_y1));
        }
    }

    fn blit_glyph(
        &mut self,
        physical: &cosmic_text::PhysicalGlyph,
        off_x: i32,
        off_y: i32,
        color: Rgba,
        clip_rect: (i32, i32, i32, i32),
    ) {
        let (pw, ph) = self.size();
        let active_clip = self.active_clip();
        let Some(img) = self
            .swash_cache
            .get_image(&mut self.font_system, physical.cache_key)
        else {
            return;
        };
        if img.placement.width == 0 || img.placement.height == 0 {
            return;
        }
        let dst_w = pw as i32;
        let dst_h = ph as i32;
        let mut pm = self.pixmap.borrow_mut();
        let data = pm.data_mut();

        let gx0 = physical.x + img.placement.left + off_x;
        let gy0 = physical.y - img.placement.top + off_y;
        let gw = img.placement.width as i32;
        let gh = img.placement.height as i32;

        let sr = color.r.clamp(0.0, 1.0);
        let sg = color.g.clamp(0.0, 1.0);
        let sb = color.b.clamp(0.0, 1.0);
        let sa = color.a.clamp(0.0, 1.0);

        for row in 0..gh {
            let py = gy0 + row;
            if py < clip_rect.1 || py >= clip_rect.3 || py < 0 || py >= dst_h {
                continue;
            }
            for col in 0..gw {
                let px = gx0 + col;
                if px < clip_rect.0 || px >= clip_rect.2 || px < 0 || px >= dst_w {
                    continue;
                }
                let mask_idx = (py * dst_w + px) as usize;
                let clip_cov = active_clip
                    .as_ref()
                    .and_then(|m| m.data().get(mask_idx).copied())
                    .map(|v| v as f32 / 255.0)
                    .unwrap_or(1.0);
                if clip_cov <= 0.001 {
                    continue;
                }

                let idx = (row * gw + col) as usize;
                let cov = match img.content {
                    cosmic_text::SwashContent::Mask => {
                        img.data.get(idx).copied().unwrap_or(0) as f32 / 255.0
                    }
                    cosmic_text::SwashContent::SubpixelMask => {
                        let base = idx * 3;
                        let r = img.data.get(base).copied().unwrap_or(0) as f32;
                        let g = img.data.get(base + 1).copied().unwrap_or(0) as f32;
                        let b = img.data.get(base + 2).copied().unwrap_or(0) as f32;
                        ((r + g + b) / 3.0) / 255.0
                    }
                    cosmic_text::SwashContent::Color => {
                        img.data.get(idx * 4 + 3).copied().unwrap_or(0) as f32 / 255.0
                    }
                };
                let alpha = cov * sa * clip_cov;
                if alpha <= 0.001 {
                    continue;
                }

                let p_off = mask_idx * 4;
                let inv_a = 1.0 - alpha;
                let dr = data[p_off] as f32 / 255.0;
                let dg = data[p_off + 1] as f32 / 255.0;
                let db = data[p_off + 2] as f32 / 255.0;
                let da = data[p_off + 3] as f32 / 255.0;

                // Premultiplied Porter-Duff SourceOver
                let out_r = (sr * alpha + dr * inv_a).clamp(0.0, 1.0);
                let out_g = (sg * alpha + dg * inv_a).clamp(0.0, 1.0);
                let out_b = (sb * alpha + db * inv_a).clamp(0.0, 1.0);
                let out_a = (alpha + da * inv_a).clamp(0.0, 1.0);

                data[p_off] = (out_r * 255.0).round() as u8;
                data[p_off + 1] = (out_g * 255.0).round() as u8;
                data[p_off + 2] = (out_b * 255.0).round() as u8;
                data[p_off + 3] = (out_a * 255.0).round() as u8;
            }
        }
    }
}

fn make_attrs<'a>(family: &'a str, weight: u16) -> Attrs<'a> {
    let trimmed = family.trim();
    let fam = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("Segoe UI Variable Text") {
        Family::Name("Inter")
    } else {
        Family::Name(trimmed)
    };
    Attrs::new()
        .family(fam)
        .weight(Weight(weight.clamp(100, 900)))
}

fn rgba_image_to_pixmap(img: &image::RgbaImage) -> Option<Pixmap> {
    let (w, h) = img.dimensions();
    let mut pm = Pixmap::new(w, h)?;
    let dst = pm.data_mut();
    for (dst_px, src_px) in dst.as_chunks_mut::<4>().0.iter_mut().zip(img.pixels()) {
        let a = src_px[3] as u32;
        dst_px[0] = ((src_px[0] as u32 * a + 127) / 255) as u8;
        dst_px[1] = ((src_px[1] as u32 * a + 127) / 255) as u8;
        dst_px[2] = ((src_px[2] as u32 * a + 127) / 255) as u8;
        dst_px[3] = src_px[3];
    }
    Some(pm)
}

fn extract_dominant_tint(img: &image::RgbaImage) -> Rgba {
    let mut buckets = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 12];
    for px in img.pixels() {
        if px[3] < 120 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if delta < 0.08 || max < 0.12 {
            continue;
        }
        let sat = delta / max;
        let hue = if (max - r).abs() < 1e-4 {
            ((g - b) / delta).rem_euclid(6.0)
        } else if (max - g).abs() < 1e-4 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        let bin = ((hue * 2.0) as usize).min(11);
        let w = sat * sat * (0.4 + 0.6 * max);
        buckets[bin].0 += r * w;
        buckets[bin].1 += g * w;
        buckets[bin].2 += b * w;
        buckets[bin].3 += w;
    }
    if let Some(&(sr, sg, sb, sw)) = buckets
        .iter()
        .max_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal))
    {
        if sw > 0.5 {
            return Rgba::new(sr / sw, sg / sw, sb / sw, 1.0);
        }
    }
    Rgba::u8(56, 189, 248, 1.0)
}
