//! High-speed software rasterizer + Win32 input/clipboard bridge for `egui`
//! on a `tao::Window`. Uses fast-paths for axis-aligned solid quads and text
//! glyph quads (99% of UI primitives) plus partial dock-only blitting when a
//! site WebView2 covers the upper window, achieving 120+ FPS scrolling at 1440p+.

use std::collections::HashMap;
use std::time::Instant;

use egui::{
    Color32, CursorIcon, Event as EguiEvent, FullOutput, ImageData, Key, Modifiers, PointerButton,
    Pos2, RawInput, Rect, TextureId, TexturesDelta, Vec2,
};
use tao::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use tao::keyboard::Key as TaoKey;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{
    GetDC, ReleaseDC, SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

const CF_UNICODETEXT: u32 = 13;

struct Texture {
    w: usize,
    h: usize,
    /// Premultiplied sRGBA (`egui::Color32`).
    pixels: Vec<Color32>,
}

pub struct EguiGdi {
    pub ctx: egui::Context,
    start: Instant,
    raw: RawInput,
    pointer_pos: Pos2,
    modifiers: Modifiers,
    textures: HashMap<TextureId, Texture>,
    /// Painted rows only: `fb_top..fb_h` of the window.
    fb: Vec<u32>,
    fb_top: usize,
    fb_w: usize,
    fb_h: usize,
    scale: f32,
    pub dirty: bool,
    pub repaint_at: Option<Instant>,
    last_cursor: CursorIcon,
}

impl EguiGdi {
    pub fn new(scale: f64, width: u32, height: u32) -> Self {
        let ctx = egui::Context::default();
        load_system_fonts(&ctx);
        configure_style(&ctx);
        let scale = scale.max(1.0) as f32;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(width as f32 / scale, height as f32 / scale),
            )),
            ..Default::default()
        };
        Self {
            ctx,
            start: Instant::now(),
            raw,
            pointer_pos: Pos2::ZERO,
            modifiers: Modifiers::default(),
            textures: HashMap::new(),
            fb: Vec::new(),
            fb_top: 0,
            fb_w: width as usize,
            fb_h: height as usize,
            scale,
            dirty: true,
            repaint_at: None,
            last_cursor: CursorIcon::Default,
        }
    }

    pub fn set_size(&mut self, width: u32, height: u32, scale: f64) {
        self.scale = scale.max(1.0) as f32;
        self.fb_w = width as usize;
        self.fb_h = height as usize;
        self.raw.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(width as f32 / self.scale, height as f32 / self.scale),
        ));
        self.dirty = true;
    }

    pub fn on_event(&mut self, ev: &WindowEvent<'_>) -> bool {
        let mut handled = false;
        match ev {
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer_pos = Pos2::new(position.x as f32 / self.scale, position.y as f32 / self.scale);
                self.raw.events.push(EguiEvent::PointerMoved(self.pointer_pos));
                handled = true;
            }
            WindowEvent::CursorLeft { .. } => {
                self.raw.events.push(EguiEvent::PointerGone);
                handled = true;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.sync_modifiers();
                if let Some(btn) = match button {
                    MouseButton::Left => Some(PointerButton::Primary),
                    MouseButton::Right => Some(PointerButton::Secondary),
                    MouseButton::Middle => Some(PointerButton::Middle),
                    _ => None,
                } {
                    self.raw.events.push(EguiEvent::PointerButton {
                        pos: self.pointer_pos,
                        button: btn,
                        pressed: *state == ElementState::Pressed,
                        modifiers: self.modifiers,
                    });
                    handled = true;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.sync_modifiers();
                let d = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(*x * 48.0, *y * 48.0),
                    MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32 / self.scale, p.y as f32 / self.scale),
                    _ => Vec2::ZERO,
                };
                if d != Vec2::ZERO {
                    self.raw.events.push(EguiEvent::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: d,
                        modifiers: self.modifiers,
                    });
                    handled = true;
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = Modifiers {
                    alt: m.alt_key(),
                    ctrl: m.control_key(),
                    shift: m.shift_key(),
                    mac_cmd: false,
                    command: m.control_key(),
                };
                self.raw.modifiers = self.modifiers;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.sync_modifiers();
                let pressed = event.state == ElementState::Pressed;
                if pressed {
                    if self.modifiers.ctrl
                        && !self.modifiers.alt
                        && let TaoKey::Character(s) = &event.logical_key
                    {
                        match s.to_ascii_lowercase().as_str() {
                            "c" | "\u{03}" => {
                                self.raw.events.push(EguiEvent::Copy);
                                self.dirty = true;
                                return true;
                            }
                            "x" | "\u{18}" => {
                                self.raw.events.push(EguiEvent::Cut);
                                self.dirty = true;
                                return true;
                            }
                            "v" | "\u{16}" => {
                                if let Some(txt) = get_clipboard() {
                                    self.raw.events.push(EguiEvent::Paste(txt));
                                }
                                self.dirty = true;
                                return true;
                            }
                            _ => {}
                        }
                    }
                    if let Some(key) = map_key(&event.logical_key) {
                        self.raw.events.push(EguiEvent::Key {
                            key,
                            physical_key: None,
                            pressed: true,
                            repeat: event.repeat,
                            modifiers: self.modifiers,
                        });
                        handled = true;
                    }
                    // Allow normal typing (!ctrl && !alt) as well as AltGr (ctrl && alt on Windows).
                    if !(self.modifiers.ctrl ^ self.modifiers.alt)
                        && let Some(txt) = event.text
                    {
                        let clean: String = txt.chars().filter(|c| !c.is_control()).collect();
                        if !clean.is_empty() {
                            self.raw.events.push(EguiEvent::Text(clean));
                            handled = true;
                        }
                    }
                } else if let Some(key) = map_key(&event.logical_key) {
                    self.raw.events.push(EguiEvent::Key {
                        key,
                        physical_key: None,
                        pressed: false,
                        repeat: false,
                        modifiers: self.modifiers,
                    });
                    handled = true;
                }
            }
            WindowEvent::Focused(f) => {
                self.raw.focused = *f;
                self.raw.events.push(EguiEvent::WindowFocused(*f));
                handled = true;
            }
            _ => {}
        }
        if handled {
            self.dirty = true;
        }
        handled
    }

    fn sync_modifiers(&mut self) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
        unsafe {
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
            let alt = (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
            self.modifiers = Modifiers { alt, ctrl, shift, mac_cmd: false, command: ctrl };
            self.raw.modifiers = self.modifiers;
        }
    }

    /// Runs `egui` and paints to `hwnd`. When `min_y_logical > 0.0` (e.g., a
    /// site WebView2 covers the top of the window), only rows from `min_y` down
    /// are rasterized and blitted. Returns a new `tao::window::CursorIcon` only
    /// when the cursor changed.
    pub fn run_and_paint(
        &mut self,
        hwnd: isize,
        min_y_logical: f32,
        run_ui: impl FnMut(&egui::Context),
    ) -> Option<tao::window::CursorIcon> {
        if self.fb_w == 0 || self.fb_h == 0 {
            return None;
        }
        let mut input = self.raw.take();
        input.time = Some(self.start.elapsed().as_secs_f64());
        input.modifiers = self.modifiers;
        input.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(self.fb_w as f32 / self.scale, self.fb_h as f32 / self.scale),
        ));
        self.ctx.set_pixels_per_point(self.scale);

        let output: FullOutput = self.ctx.run(input, run_ui);
        self.dirty = false;

        // 8 ms (125 Hz) smooth repaint cadence for animations / scrolling on high-Hz monitors.
        self.repaint_at = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .and_then(|vo| {
                if vo.repaint_delay.is_zero() {
                    Some(Instant::now() + std::time::Duration::from_millis(8))
                } else if vo.repaint_delay < std::time::Duration::from_secs(10) {
                    Some(Instant::now() + vo.repaint_delay)
                } else {
                    None
                }
            });

        for cmd in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(txt) = cmd {
                set_clipboard(txt);
            }
        }
        let cursor_update = if output.platform_output.cursor_icon != self.last_cursor {
            self.last_cursor = output.platform_output.cursor_icon;
            Some(map_cursor(self.last_cursor))
        } else {
            None
        };

        self.apply_textures(&output.textures_delta);
        let primitives = self.ctx.tessellate(output.shapes, self.scale);
        let min_y_px = ((min_y_logical * self.scale).floor() as usize).min(self.fb_h);
        self.rasterize(&primitives, min_y_px);
        self.blit(hwnd, min_y_px);
        cursor_update
    }

    #[cfg(test)]
    pub fn render_offscreen(&mut self, mut run_ui: impl FnMut(&egui::Context)) -> &[u32] {
        // Run two frames so egui layout/animations settle to steady state.
        for _ in 0..2 {
            let mut input = self.raw.take();
            input.time = Some(self.start.elapsed().as_secs_f64());
            input.screen_rect = Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(self.fb_w as f32 / self.scale, self.fb_h as f32 / self.scale),
            ));
            self.ctx.set_pixels_per_point(self.scale);
            let output: FullOutput = self.ctx.run(input, &mut run_ui);
            self.apply_textures(&output.textures_delta);
            let primitives = self.ctx.tessellate(output.shapes, self.scale);
            self.rasterize(&primitives, 0);
        }
        &self.fb
    }

    fn apply_textures(&mut self, delta: &TexturesDelta) {
        for (id, image_delta) in &delta.set {
            let (w, h, pixels): (usize, usize, Vec<Color32>) = match &image_delta.image {
                ImageData::Color(c) => (c.size[0], c.size[1], c.pixels.clone()),
                ImageData::Font(f) => (f.size[0], f.size[1], f.srgba_pixels(None).collect()),
            };
            if let Some(pos) = image_delta.pos {
                if let Some(tex) = self.textures.get_mut(id) {
                    if pos[0] >= tex.w {
                        continue;
                    }
                    let copy_w = w.min(tex.w.saturating_sub(pos[0]));
                    for y in 0..h {
                        let dy = pos[1] + y;
                        if dy >= tex.h {
                            continue;
                        }
                        let dst_row = dy * tex.w + pos[0];
                        tex.pixels[dst_row..dst_row + copy_w].copy_from_slice(&pixels[y * w..y * w + copy_w]);
                    }
                }
            } else {
                self.textures.insert(*id, Texture { w, h, pixels });
            }
        }
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    fn rasterize(&mut self, primitives: &[egui::ClippedPrimitive], min_y_px: usize) {
        let w = self.fb_w;
        let h = self.fb_h;
        let bg = 0xFF_0E_0E_10u32;
        prepare_strip(&mut self.fb, w * (h - min_y_px), bg);
        self.fb_top = min_y_px;
        let top = min_y_px;
        let scale = self.scale;

        for prim in primitives {
            let egui::epaint::Primitive::Mesh(mesh) = &prim.primitive else { continue };
            let clip_min_x = ((prim.clip_rect.min.x * scale).floor() as i32).max(0);
            let clip_min_y = ((prim.clip_rect.min.y * scale).floor() as i32).max(min_y_px as i32);
            let clip_max_x = ((prim.clip_rect.max.x * scale).ceil() as i32).min(w as i32);
            let clip_max_y = ((prim.clip_rect.max.y * scale).ceil() as i32).min(h as i32);
            if clip_min_x >= clip_max_x || clip_min_y >= clip_max_y {
                continue;
            }
            let tex = self.textures.get(&mesh.texture_id);
            let verts = &mesh.vertices;
            let idxs = &mesh.indices;
            let mut i = 0usize;

            while i + 2 < idxs.len() {
                // Fast-path: detect axis-aligned quad pairs (6 indices = 2 triangles sharing 2 vertices).
                if i + 5 < idxs.len()
                    && let Some(q) = detect_aa_quad(verts, &idxs[i..i + 6], scale)
                {
                    let x0 = (q.x0.round() as i32).max(clip_min_x);
                    let y0 = (q.y0.round() as i32).max(clip_min_y);
                    let x1 = (q.x1.round() as i32).min(clip_max_x);
                    let y1 = (q.y1.round() as i32).min(clip_max_y);
                    if x0 < x1 && y0 < y1 {
                        if q.untextured || tex.is_none() {
                            fill_solid_rect(&mut self.fb, w, x0 as usize, y0 as usize - top, x1 as usize, y1 as usize - top, q.color);
                        } else if let Some(t) = tex {
                            fill_textured_rect(&mut self.fb, w, top, x0, y0, x1, y1, &q, t);
                        }
                    }
                    i += 6;
                    continue;
                }

                // General triangle fallback (rounded corners, circles, diagonal strokes).
                raster_tri(
                    &mut self.fb,
                    w,
                    top,
                    verts[idxs[i] as usize],
                    verts[idxs[i + 1] as usize],
                    verts[idxs[i + 2] as usize],
                    scale,
                    clip_min_x,
                    clip_min_y,
                    clip_max_x,
                    clip_max_y,
                    tex,
                );
                i += 3;
            }
        }
    }

    fn blit(&self, hwnd: isize, min_y_px: usize) {
        debug_assert_eq!(self.fb_top, min_y_px);
        if self.fb.len() != self.fb_w * self.fb_h.saturating_sub(min_y_px) || self.fb.is_empty() {
            return;
        }
        let strip_h = self.fb_h - min_y_px;
        unsafe {
            let hwnd = HWND(hwnd as _);
            let hdc = GetDC(Some(hwnd));
            if hdc.is_invalid() {
                return;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: self.fb_w as i32,
                    biHeight: -(strip_h as i32), // top-down strip
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let ptr = self.fb.as_ptr();
            SetDIBitsToDevice(
                hdc,
                0,
                min_y_px as i32,
                self.fb_w as u32,
                strip_h as u32,
                0,
                0,
                0,
                strip_h as u32,
                ptr as *const _,
                &bmi,
                DIB_RGB_COLORS,
            );
            let _ = ReleaseDC(Some(hwnd), hdc);
        }
    }
}

/// Clears the framebuffer to `bg` at `len` pixels, giving memory back when it
/// shrinks a lot (a full Settings page back to just the dock strip).
fn prepare_strip(fb: &mut Vec<u32>, len: usize, bg: u32) {
    if fb.capacity() < len || fb.capacity() / 2 > len {
        *fb = Vec::new(); // free the old buffer before allocating the new one
        fb.reserve_exact(len);
    }
    fb.clear();
    fb.resize(len, bg);
}

struct AaQuad {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    color: Color32,
    untextured: bool,
}

#[inline]
fn detect_aa_quad(verts: &[egui::epaint::Vertex], idx: &[u32], scale: f32) -> Option<AaQuad> {
    // Collect up to 4 unique vertices from the 6 indices.
    let v0 = verts[idx[0] as usize];
    let c = v0.color;
    let mut min_x = v0.pos.x;
    let mut max_x = v0.pos.x;
    let mut min_y = v0.pos.y;
    let mut max_y = v0.pos.y;
    let mut min_u = v0.uv.x;
    let mut max_u = v0.uv.x;
    let mut min_v = v0.uv.y;
    let mut max_v = v0.uv.y;

    for &k in &idx[1..6] {
        let v = verts[k as usize];
        if v.color != c {
            return None;
        }
        min_x = min_x.min(v.pos.x);
        max_x = max_x.max(v.pos.x);
        min_y = min_y.min(v.pos.y);
        max_y = max_y.max(v.pos.y);
        min_u = min_u.min(v.uv.x);
        max_u = max_u.max(v.uv.x);
        min_v = min_v.min(v.uv.y);
        max_v = max_v.max(v.uv.y);
    }

    // Verify all 6 vertices lie on the 4 corners of the bounding box AND UVs align monotonically.
    let eps = 0.01;
    let untextured = max_u <= 0.0001 && max_v <= 0.0001;
    for &k in &idx[..6] {
        let v = verts[k as usize];
        let at_left = (v.pos.x - min_x).abs() < eps;
        let at_right = (v.pos.x - max_x).abs() < eps;
        let at_top = (v.pos.y - min_y).abs() < eps;
        let at_bot = (v.pos.y - max_y).abs() < eps;
        if !(at_left || at_right) || !(at_top || at_bot) {
            return None;
        }
        if !untextured {
            let want_u = if at_left { min_u } else { max_u };
            let want_v = if at_top { min_v } else { max_v };
            if (v.uv.x - want_u).abs() > 1e-4 || (v.uv.y - want_v).abs() > 1e-4 {
                return None;
            }
        }
    }

    // Check total area of the 2 triangles equals the full rectangle area (so it isn't a degenerate pair).
    let a1 = edge(
        verts[idx[0] as usize].pos.x,
        verts[idx[0] as usize].pos.y,
        verts[idx[1] as usize].pos.x,
        verts[idx[1] as usize].pos.y,
        verts[idx[2] as usize].pos.x,
        verts[idx[2] as usize].pos.y,
    )
    .abs();
    let a2 = edge(
        verts[idx[3] as usize].pos.x,
        verts[idx[3] as usize].pos.y,
        verts[idx[4] as usize].pos.x,
        verts[idx[4] as usize].pos.y,
        verts[idx[5] as usize].pos.x,
        verts[idx[5] as usize].pos.y,
    )
    .abs();
    let rect_area = (max_x - min_x) * (max_y - min_y);
    if ((a1 + a2) * 0.5 - rect_area).abs() > rect_area * 0.02 + 0.01 {
        return None;
    }

    Some(AaQuad {
        x0: min_x * scale,
        y0: min_y * scale,
        x1: max_x * scale,
        y1: max_y * scale,
        u0: min_u,
        v0: min_v,
        u1: max_u,
        v1: max_v,
        color: c,
        untextured,
    })
}

#[inline]
fn fill_solid_rect(fb: &mut [u32], stride: usize, x0: usize, y0: usize, x1: usize, y1: usize, c: Color32) {
    let sa = c.a() as u32;
    if sa == 0 {
        return;
    }
    let sr = c.r() as u32;
    let sg = c.g() as u32;
    let sb = c.b() as u32;
    if sa >= 255 {
        let px = 0xFF00_0000 | (sr << 16) | (sg << 8) | sb;
        for y in y0..y1 {
            let row = y * stride;
            fb[row + x0..row + x1].fill(px);
        }
    } else {
        let inv = 255 - sa;
        for y in y0..y1 {
            let row = &mut fb[y * stride + x0..y * stride + x1];
            for dst in row {
                let d = *dst;
                let dr = (d >> 16) & 0xFF;
                let dg = (d >> 8) & 0xFF;
                let db = d & 0xFF;
                let or = (sr + (dr * inv + 127) / 255).min(255);
                let og = (sg + (dg * inv + 127) / 255).min(255);
                let ob = (sb + (db * inv + 127) / 255).min(255);
                *dst = 0xFF00_0000 | (or << 16) | (og << 8) | ob;
            }
        }
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn fill_textured_rect(fb: &mut [u32], stride: usize, top: usize, x0: i32, y0: i32, x1: i32, y1: i32, q: &AaQuad, tex: &Texture) {
    if tex.w == 0 || tex.h == 0 {
        return;
    }
    let qw = (q.x1 - q.x0).max(1e-4);
    let qh = (q.y1 - q.y0).max(1e-4);
    let du = (q.u1 - q.u0) / qw;
    let dv = (q.v1 - q.v0) / qh;
    let sr = q.color.r() as u32;
    let sg = q.color.g() as u32;
    let sb = q.color.b() as u32;
    let sa = q.color.a() as u32;
    if sa == 0 {
        return;
    }
    let tw = tex.w as f32;
    let th = tex.h as f32;
    let max_tx = tex.w - 1;
    let max_ty = tex.h - 1;

    for py in y0..y1 {
        let v = (q.v0 + ((py as f32 + 0.5) - q.y0) * dv).clamp(0.0, 1.0);
        let ty = ((v * th) as usize).min(max_ty);
        let tex_row = ty * tex.w;
        let fb_row = (py as usize - top) * stride;
        let mut u = q.u0 + ((x0 as f32 + 0.5) - q.x0) * du;
        for px in x0..x1 {
            let tx = ((u.clamp(0.0, 1.0) * tw) as usize).min(max_tx);
            let tc = tex.pixels[tex_row + tx];
            u += du;
            let ta = tc.a() as u32;
            if ta == 0 {
                continue;
            }
            let fa = (sa * ta + 127) / 255;
            if fa == 0 {
                continue;
            }
            let fr = (sr * tc.r() as u32 + 127) / 255;
            let fg = (sg * tc.g() as u32 + 127) / 255;
            let fb_c = (sb * tc.b() as u32 + 127) / 255;
            let slot = &mut fb[fb_row + px as usize];
            if fa >= 255 {
                *slot = 0xFF00_0000 | (fr << 16) | (fg << 8) | fb_c;
            } else {
                let inv = 255 - fa;
                let d = *slot;
                let dr = (d >> 16) & 0xFF;
                let dg = (d >> 8) & 0xFF;
                let db = d & 0xFF;
                let or = (fr + (dr * inv + 127) / 255).min(255);
                let og = (fg + (dg * inv + 127) / 255).min(255);
                let ob = (fb_c + (db * inv + 127) / 255).min(255);
                *slot = 0xFF00_0000 | (or << 16) | (og << 8) | ob;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn raster_tri(
    fb: &mut [u32],
    w: usize,
    top: usize,
    v0: egui::epaint::Vertex,
    v1: egui::epaint::Vertex,
    v2: egui::epaint::Vertex,
    scale: f32,
    clip_min_x: i32,
    clip_min_y: i32,
    clip_max_x: i32,
    clip_max_y: i32,
    tex: Option<&Texture>,
) {
    let mut v1 = v1;
    let mut v2 = v2;
    let x0 = v0.pos.x * scale;
    let y0 = v0.pos.y * scale;
    let mut x1 = v1.pos.x * scale;
    let mut y1 = v1.pos.y * scale;
    let mut x2 = v2.pos.x * scale;
    let mut y2 = v2.pos.y * scale;

    let mut area = edge(x0, y0, x1, y1, x2, y2);
    if area.abs() < 1e-4 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut v1, &mut v2);
        std::mem::swap(&mut x1, &mut x2);
        std::mem::swap(&mut y1, &mut y2);
        area = -area;
    }
    let inv_area = 1.0 / area;

    // Top-left edge fill rule so shared diagonal edges of translucent triangles
    // are never double-blended or skipped.
    let is_top_left = |ax: f32, ay: f32, bx: f32, by: f32| (ay == by && bx < ax) || by > ay;
    let tl0 = is_top_left(x1, y1, x2, y2);
    let tl1 = is_top_left(x2, y2, x0, y0);
    let tl2 = is_top_left(x0, y0, x1, y1);

    let min_x = (x0.min(x1).min(x2).floor() as i32).max(clip_min_x);
    let max_x = (x0.max(x1).max(x2).ceil() as i32).min(clip_max_x - 1);
    let min_y = (y0.min(y1).min(y2).floor() as i32).max(clip_min_y);
    let max_y = (y0.max(y1).max(y2).ceil() as i32).min(clip_max_y - 1);
    if min_x > max_x || min_y > max_y {
        return;
    }

    let flat_color = v0.color == v1.color && v1.color == v2.color;
    let untextured = tex.is_none_or(|t| t.w == 0 || t.h == 0)
        || (v0.uv.x <= 0.0001 && v0.uv.y <= 0.0001 && v1.uv.x <= 0.0001 && v1.uv.y <= 0.0001 && v2.uv.x <= 0.0001 && v2.uv.y <= 0.0001);

    // Incremental edge steps.
    let dw0_dx = (y2 - y1) * inv_area;
    let dw0_dy = (x1 - x2) * inv_area;
    let dw1_dx = (y0 - y2) * inv_area;
    let dw1_dy = (x2 - x0) * inv_area;

    let start_x = min_x as f32 + 0.5;
    let start_y = min_y as f32 + 0.5;
    let mut w0_row = edge(x1, y1, x2, y2, start_x, start_y) * inv_area;
    let mut w1_row = edge(x2, y2, x0, y0, start_x, start_y) * inv_area;

    for py in min_y..=max_y {
        let mut w0 = w0_row;
        let mut w1 = w1_row;
        let row = (py as usize - top) * w;
        for px in min_x..=max_x {
            let w2 = 1.0 - w0 - w1;
            let inside = (if tl0 { w0 >= 0.0 } else { w0 > 0.0 })
                && (if tl1 { w1 >= 0.0 } else { w1 > 0.0 })
                && (if tl2 { w2 >= 0.0 } else { w2 > 0.0 });
            if inside {
                let (sr, sg, sb, sa) = if flat_color {
                    (v0.color.r() as u32, v0.color.g() as u32, v0.color.b() as u32, v0.color.a() as u32)
                } else {
                    (
                        (v0.color.r() as f32 * w0 + v1.color.r() as f32 * w1 + v2.color.r() as f32 * w2).clamp(0.0, 255.0) as u32,
                        (v0.color.g() as f32 * w0 + v1.color.g() as f32 * w1 + v2.color.g() as f32 * w2).clamp(0.0, 255.0) as u32,
                        (v0.color.b() as f32 * w0 + v1.color.b() as f32 * w1 + v2.color.b() as f32 * w2).clamp(0.0, 255.0) as u32,
                        (v0.color.a() as f32 * w0 + v1.color.a() as f32 * w1 + v2.color.a() as f32 * w2).clamp(0.0, 255.0) as u32,
                    )
                };

                let (fr, fg, fb_c, fa) = if untextured {
                    (sr, sg, sb, sa)
                } else if let Some(t) = tex {
                    let u = (v0.uv.x * w0 + v1.uv.x * w1 + v2.uv.x * w2).clamp(0.0, 1.0);
                    let v = (v0.uv.y * w0 + v1.uv.y * w1 + v2.uv.y * w2).clamp(0.0, 1.0);
                    let tx = ((u * t.w as f32) as usize).min(t.w - 1);
                    let ty = ((v * t.h as f32) as usize).min(t.h - 1);
                    let tc = t.pixels[ty * t.w + tx];
                    (
                        (sr * tc.r() as u32 + 127) / 255,
                        (sg * tc.g() as u32 + 127) / 255,
                        (sb * tc.b() as u32 + 127) / 255,
                        (sa * tc.a() as u32 + 127) / 255,
                    )
                } else {
                    (sr, sg, sb, sa)
                };

                if fa > 0 {
                    let slot = &mut fb[row + px as usize];
                    if fa >= 255 {
                        *slot = 0xFF00_0000 | (fr << 16) | (fg << 8) | fb_c;
                    } else {
                        let inv = 255 - fa;
                        let dst = *slot;
                        let dr = (dst >> 16) & 0xFF;
                        let dg = (dst >> 8) & 0xFF;
                        let db = dst & 0xFF;
                        let or = (fr + (dr * inv + 127) / 255).min(255);
                        let og = (fg + (dg * inv + 127) / 255).min(255);
                        let ob = (fb_c + (db * inv + 127) / 255).min(255);
                        *slot = 0xFF00_0000 | (or << 16) | (og << 8) | ob;
                    }
                }
            }
            w0 += dw0_dx;
            w1 += dw1_dx;
        }
        w0_row += dw0_dy;
        w1_row += dw1_dy;
    }
}

#[inline]
fn edge(ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    (cx - ax) * (by - ay) - (cy - ay) * (bx - ax)
}

fn load_system_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::empty();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let fonts_dir = std::path::PathBuf::from(windir).join("Fonts");

    for (key, file) in [
        ("segoe", "segoeui.ttf"),
        ("segoe_sym", "seguisym.ttf"),
        ("arial", "arial.ttf"),
        ("segoe_sb", "seguisb.ttf"),
        ("segoe_b", "segoeuib.ttf"),
        ("consola", "consola.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(fonts_dir.join(file)) {
            defs.font_data.insert(key.into(), egui::FontData::from_owned(bytes).into());
        }
    }

    let push_if = |defs: &mut egui::FontDefinitions, fam: egui::FontFamily, keys: &[&str]| {
        for &k in keys {
            if defs.font_data.contains_key(k) {
                defs.families.entry(fam.clone()).or_default().push(k.into());
            }
        }
    };

    push_if(&mut defs, egui::FontFamily::Proportional, &["segoe", "segoe_sym", "arial"]);
    push_if(
        &mut defs,
        egui::FontFamily::Name("semibold".into()),
        &["segoe_sb", "segoe_b", "segoe", "segoe_sym", "arial"],
    );
    push_if(&mut defs, egui::FontFamily::Monospace, &["consola", "segoe", "segoe_sym", "arial"]);

    if !defs.font_data.is_empty() {
        ctx.set_fonts(defs);
    }
}

fn configure_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(0x0B, 0x0C, 0x10);
    visuals.window_fill = Color32::from_rgb(0x15, 0x18, 0x21);
    visuals.extreme_bg_color = Color32::from_rgb(0x0E, 0x10, 0x16);
    visuals.faint_bg_color = Color32::from_rgb(0x13, 0x16, 0x1E);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x2D, 0x3D));
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(0x15, 0x18, 0x21);
    visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(0xF3, 0xF5, 0xF8);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x24, 0x28, 0x36));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x1C, 0x20, 0x2C);
    visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(0xF3, 0xF5, 0xF8);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x2D, 0x3D));
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x25, 0x2A, 0x38);
    visuals.widgets.hovered.fg_stroke.color = Color32::WHITE;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x3B, 0x43, 0x5A));
    visuals.widgets.active.bg_fill = Color32::from_rgb(0x2B, 0x31, 0x42);
    visuals.widgets.active.fg_stroke.color = Color32::WHITE;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x22, 0xD3, 0xEE));
    visuals.selection.bg_fill = Color32::from_rgb(0x12, 0x3A, 0x46);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x22, 0xD3, 0xEE));
    ctx.set_visuals(visuals);
}

fn map_cursor(icon: CursorIcon) -> tao::window::CursorIcon {
    match icon {
        CursorIcon::PointingHand => tao::window::CursorIcon::Hand,
        CursorIcon::Text => tao::window::CursorIcon::Text,
        CursorIcon::ResizeHorizontal => tao::window::CursorIcon::EwResize,
        CursorIcon::ResizeVertical => tao::window::CursorIcon::NsResize,
        _ => tao::window::CursorIcon::Default,
    }
}

fn map_key(k: &TaoKey<'_>) -> Option<Key> {
    match k {
        TaoKey::ArrowDown => Some(Key::ArrowDown),
        TaoKey::ArrowLeft => Some(Key::ArrowLeft),
        TaoKey::ArrowRight => Some(Key::ArrowRight),
        TaoKey::ArrowUp => Some(Key::ArrowUp),
        TaoKey::Escape => Some(Key::Escape),
        TaoKey::Tab => Some(Key::Tab),
        TaoKey::Backspace => Some(Key::Backspace),
        TaoKey::Enter => Some(Key::Enter),
        TaoKey::Space => Some(Key::Space),
        TaoKey::Insert => Some(Key::Insert),
        TaoKey::Delete => Some(Key::Delete),
        TaoKey::Home => Some(Key::Home),
        TaoKey::End => Some(Key::End),
        TaoKey::PageUp => Some(Key::PageUp),
        TaoKey::PageDown => Some(Key::PageDown),
        TaoKey::F5 => Some(Key::F5),
        TaoKey::F11 => Some(Key::F11),
        TaoKey::Character(s) => match s.to_ascii_lowercase().as_str() {
            "a" | "\u{01}" => Some(Key::A),
            "c" | "\u{03}" => Some(Key::C),
            "d" | "\u{04}" => Some(Key::D),
            "l" | "\u{0c}" => Some(Key::L),
            "p" | "\u{10}" => Some(Key::P),
            "r" | "\u{12}" => Some(Key::R),
            "v" | "\u{16}" => Some(Key::V),
            "x" | "\u{18}" => Some(Key::X),
            "z" | "\u{1a}" => Some(Key::Z),
            "1" => Some(Key::Num1),
            "2" => Some(Key::Num2),
            "3" => Some(Key::Num3),
            "," => Some(Key::Comma),
            _ => None,
        },
        _ => None,
    }
}

pub fn get_clipboard() -> Option<String> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let res = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h: HANDLE| {
            let ptr = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 65_536 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            let _ = GlobalUnlock(HGLOBAL(h.0));
            Some(s)
        });
        let _ = CloseClipboard();
        res
    }
}

pub fn set_clipboard(text: &str) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let dst = GlobalLock(hmem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                let _ = GlobalUnlock(hmem);
                if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))).is_err() {
                    let _ = GlobalFree(Some(hmem));
                }
            } else {
                let _ = GlobalFree(Some(hmem));
            }
        }
        let _ = CloseClipboard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(top: usize) -> EguiGdi {
        let mut g = EguiGdi::new(1.0, 320, 200);
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 200.0))), ..Default::default() };
        let out = g.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for i in 0..8 {
                    let _ = ui.button(format!("Row {i}"));
                }
                ui.painter().circle_filled(Pos2::new(250.0, 150.0), 30.0, Color32::from_rgb(200, 40, 90));
            });
        });
        g.apply_textures(&out.textures_delta);
        let prims = g.ctx.tessellate(out.shapes, 1.0);
        g.rasterize(&prims, top);
        g
    }

    #[test]
    fn dock_strip_matches_the_same_rows_of_a_full_paint() {
        let full = painted(0);
        assert_eq!(full.fb.len(), 320 * 200);
        assert!(full.fb[320 * 120..].iter().any(|p| *p != full.fb[320 * 199]), "nothing drawn in the strip");
        for top in [1, 97, 120, 199] {
            let strip = painted(top);
            assert_eq!(strip.fb.len(), 320 * (200 - top));
            // Rounded edges may differ by a rounding step, because clipping starts their edge maths lower.
            let max = strip.fb.iter().zip(&full.fb[320 * top..]).flat_map(|(a, b)| {
                (0..3).map(move |c| ((a >> (c * 8)) & 0xFF).abs_diff((b >> (c * 8)) & 0xFF))
            }).max().unwrap();
            assert!(max <= 1, "strip from row {top} differs by {max}");
        }
        assert!(painted(200).fb.is_empty());
    }

    #[test]
    fn framebuffer_shrinks_when_only_the_dock_is_painted() {
        let mut fb = Vec::new();
        prepare_strip(&mut fb, 2560 * 1440, 0);
        prepare_strip(&mut fb, 2560 * 50, 7);
        assert!(fb.capacity() < 2560 * 100);
        assert!(fb.len() == 2560 * 50 && fb.iter().all(|p| *p == 7));
    }
}
