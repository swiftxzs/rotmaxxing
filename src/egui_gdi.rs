//! Lightweight software rasterizer + Win32 input/clipboard bridge for `egui`
//! on a `tao::Window`. Renders directly to the window via `SetDIBitsToDevice`
//! with zero GPU/OpenGL/DX12 surface conflicts with child WebView2 HWNDs.

use std::collections::HashMap;
use std::time::Instant;

use egui::{
    Color32, CursorIcon, Event as EguiEvent, FullOutput, ImageData, Key, Modifiers, PointerButton,
    Pos2, RawInput, Rect, TextureId, TexturesDelta, Vec2,
};
use tao::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use tao::keyboard::Key as TaoKey;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{
    GetDC, ReleaseDC, SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::{
    LoadCursorW, SetCursor, IDC_ARROW, IDC_HAND, IDC_IBEAM,
};

const CF_UNICODETEXT: u32 = 13;

struct Texture {
    w: usize,
    h: usize,
    /// Straight-alpha RGBA (`egui::Color32` is premultiplied sRGBA).
    pixels: Vec<Color32>,
}

pub struct EguiGdi {
    pub ctx: egui::Context,
    start: Instant,
    raw: RawInput,
    pointer_pos: Pos2,
    modifiers: Modifiers,
    textures: HashMap<TextureId, Texture>,
    fb: Vec<u32>,
    fb_w: usize,
    fb_h: usize,
    scale: f32,
    pub dirty: bool,
    pub repaint_at: Option<Instant>,
}

impl EguiGdi {
    pub fn new(scale: f64, width: u32, height: u32) -> Self {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let scale = scale.max(1.0) as f32;
        let mut raw = RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(width as f32 / scale, height as f32 / scale),
        ));
        Self {
            ctx,
            start: Instant::now(),
            raw,
            pointer_pos: Pos2::ZERO,
            modifiers: Modifiers::default(),
            textures: HashMap::new(),
            fb: Vec::new(),
            fb_w: width as usize,
            fb_h: height as usize,
            scale,
            dirty: true,
            repaint_at: None,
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
                let d = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(*x * 36.0, *y * 36.0),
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
                let pressed = event.state == ElementState::Pressed;
                if pressed {
                    if self.modifiers.ctrl {
                        if let TaoKey::Character(s) = &event.logical_key {
                            match s.to_ascii_lowercase().as_str() {
                                "c" => {
                                    self.raw.events.push(EguiEvent::Copy);
                                    self.dirty = true;
                                    return true;
                                }
                                "x" => {
                                    self.raw.events.push(EguiEvent::Cut);
                                    self.dirty = true;
                                    return true;
                                }
                                "v" => {
                                    if let Some(txt) = get_clipboard() {
                                        self.raw.events.push(EguiEvent::Paste(txt));
                                    }
                                    self.dirty = true;
                                    return true;
                                }
                                _ => {}
                            }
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
                    if !self.modifiers.ctrl && !self.modifiers.alt {
                        if let Some(txt) = event.text {
                            let clean: String = txt.chars().filter(|c| !c.is_control()).collect();
                            if !clean.is_empty() {
                                self.raw.events.push(EguiEvent::Text(clean));
                                handled = true;
                            }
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

    pub fn run_and_paint(&mut self, hwnd: isize, run_ui: impl FnMut(&egui::Context)) {
        if self.fb_w == 0 || self.fb_h == 0 {
            return;
        }
        let mut input = self.raw.take();
        input.time = Some(self.start.elapsed().as_secs_f64());
        input.modifiers = self.modifiers;
        input.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(self.fb_w as f32 / self.scale, self.fb_h as f32 / self.scale),
        ));
        // Keep viewport pixels_per_point accurate for HiDPI crispness.
        self.ctx.set_pixels_per_point(self.scale);

        let output: FullOutput = self.ctx.run(input, run_ui);
        self.dirty = false;

        // Schedule repaint if egui requested one (animations / cursor blink).
        self.repaint_at = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .and_then(|vo| {
                if vo.repaint_delay.is_zero() {
                    Some(Instant::now() + std::time::Duration::from_millis(16))
                } else if vo.repaint_delay < std::time::Duration::from_secs(10) {
                    Some(Instant::now() + vo.repaint_delay)
                } else {
                    None
                }
            });

        // Handle clipboard output and cursor icon.
        for cmd in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(txt) = cmd {
                set_clipboard(txt);
            }
        }
        apply_cursor(output.platform_output.cursor_icon);

        self.apply_textures(&output.textures_delta);
        let primitives = self.ctx.tessellate(output.shapes, self.scale);
        self.rasterize(&primitives);
        self.blit(hwnd);
    }

    fn apply_textures(&mut self, delta: &TexturesDelta) {
        for (id, image_delta) in &delta.set {
            let (w, h, pixels): (usize, usize, Vec<Color32>) = match &image_delta.image {
                ImageData::Color(c) => (c.size[0], c.size[1], c.pixels.clone()),
                ImageData::Font(f) => (f.size[0], f.size[1], f.srgba_pixels(None).collect()),
            };
            if let Some(pos) = image_delta.pos {
                if let Some(tex) = self.textures.get_mut(id) {
                    for y in 0..h {
                        let dy = pos[1] + y;
                        if dy >= tex.h {
                            continue;
                        }
                        for x in 0..w {
                            let dx = pos[0] + x;
                            if dx < tex.w {
                                tex.pixels[dy * tex.w + dx] = pixels[y * w + x];
                            }
                        }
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

    fn rasterize(&mut self, primitives: &[egui::ClippedPrimitive]) {
        let w = self.fb_w;
        let h = self.fb_h;
        let bg = 0xFF_0E_0E_10u32;
        if self.fb.len() != w * h {
            self.fb.resize(w * h, bg);
        } else {
            self.fb.fill(bg);
        }
        let scale = self.scale;

        for prim in primitives {
            let egui::epaint::Primitive::Mesh(mesh) = &prim.primitive else { continue };
            let clip_min_x = ((prim.clip_rect.min.x * scale).floor() as i32).max(0);
            let clip_min_y = ((prim.clip_rect.min.y * scale).floor() as i32).max(0);
            let clip_max_x = ((prim.clip_rect.max.x * scale).ceil() as i32).min(w as i32);
            let clip_max_y = ((prim.clip_rect.max.y * scale).ceil() as i32).min(h as i32);
            if clip_min_x >= clip_max_x || clip_min_y >= clip_max_y {
                continue;
            }
            let tex = self.textures.get(&mesh.texture_id);

            for tri in mesh.indices.chunks_exact(3) {
                let v0 = mesh.vertices[tri[0] as usize];
                let v1 = mesh.vertices[tri[1] as usize];
                let v2 = mesh.vertices[tri[2] as usize];

                let x0 = v0.pos.x * scale;
                let y0 = v0.pos.y * scale;
                let x1 = v1.pos.x * scale;
                let y1 = v1.pos.y * scale;
                let x2 = v2.pos.x * scale;
                let y2 = v2.pos.y * scale;

                let area = edge(x0, y0, x1, y1, x2, y2);
                if area.abs() < 1e-4 {
                    continue;
                }
                let inv_area = 1.0 / area;

                let min_x = (x0.min(x1).min(x2).floor() as i32).max(clip_min_x);
                let max_x = (x0.max(x1).max(x2).ceil() as i32).min(clip_max_x - 1);
                let min_y = (y0.min(y1).min(y2).floor() as i32).max(clip_min_y);
                let max_y = (y0.max(y1).max(y2).ceil() as i32).min(clip_max_y - 1);
                if min_x > max_x || min_y > max_y {
                    continue;
                }

                // Fast check: uniform vertex color and untextured (uv at (0,0) white pixel).
                let flat_color = v0.color == v1.color && v1.color == v2.color;
                let untextured = tex.is_none()
                    || (v0.uv.x <= 0.0001 && v0.uv.y <= 0.0001 && v1.uv.x <= 0.0001 && v1.uv.y <= 0.0001 && v2.uv.x <= 0.0001 && v2.uv.y <= 0.0001);

                for py in min_y..=max_y {
                    let cy = py as f32 + 0.5;
                    let row = py as usize * w;
                    for px in min_x..=max_x {
                        let cx = px as f32 + 0.5;
                        let w0 = edge(x1, y1, x2, y2, cx, cy) * inv_area;
                        let w1 = edge(x2, y2, x0, y0, cx, cy) * inv_area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                            continue;
                        }

                        let (sr, sg, sb, sa) = if flat_color {
                            (v0.color.r() as u32, v0.color.g() as u32, v0.color.b() as u32, v0.color.a() as u32)
                        } else {
                            let r = (v0.color.r() as f32 * w0 + v1.color.r() as f32 * w1 + v2.color.r() as f32 * w2).clamp(0.0, 255.0) as u32;
                            let g = (v0.color.g() as f32 * w0 + v1.color.g() as f32 * w1 + v2.color.g() as f32 * w2).clamp(0.0, 255.0) as u32;
                            let b = (v0.color.b() as f32 * w0 + v1.color.b() as f32 * w1 + v2.color.b() as f32 * w2).clamp(0.0, 255.0) as u32;
                            let a = (v0.color.a() as f32 * w0 + v1.color.a() as f32 * w1 + v2.color.a() as f32 * w2).clamp(0.0, 255.0) as u32;
                            (r, g, b, a)
                        };

                        let (fr, fg, fb_c, fa) = if untextured {
                            (sr, sg, sb, sa)
                        } else if let Some(t) = tex {
                            let u = (v0.uv.x * w0 + v1.uv.x * w1 + v2.uv.x * w2).clamp(0.0, 1.0);
                            let v = (v0.uv.y * w0 + v1.uv.y * w1 + v2.uv.y * w2).clamp(0.0, 1.0);
                            let tc = sample_bilinear(t, u, v);
                            (
                                (sr * tc.r() as u32 + 127) / 255,
                                (sg * tc.g() as u32 + 127) / 255,
                                (sb * tc.b() as u32 + 127) / 255,
                                (sa * tc.a() as u32 + 127) / 255,
                            )
                        } else {
                            (sr, sg, sb, sa)
                        };

                        if fa == 0 {
                            continue;
                        }
                        let dst = self.fb[row + px as usize];
                        if fa >= 255 {
                            self.fb[row + px as usize] = 0xFF00_0000 | (fr << 16) | (fg << 8) | fb_c;
                        } else {
                            // egui colors are premultiplied sRGBA: out = src + dst * (1 - src_a)
                            let inv = 255 - fa;
                            let dr = (dst >> 16) & 0xFF;
                            let dg = (dst >> 8) & 0xFF;
                            let db = dst & 0xFF;
                            let or = (fr + (dr * inv + 127) / 255).min(255);
                            let og = (fg + (dg * inv + 127) / 255).min(255);
                            let ob = (fb_c + (db * inv + 127) / 255).min(255);
                            self.fb[row + px as usize] = 0xFF00_0000 | (or << 16) | (og << 8) | ob;
                        }
                    }
                }
            }
        }
    }

    fn blit(&self, hwnd: isize) {
        if self.fb.is_empty() || self.fb_w == 0 || self.fb_h == 0 {
            return;
        }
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
                    biHeight: -(self.fb_h as i32), // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            SetDIBitsToDevice(
                hdc,
                0,
                0,
                self.fb_w as u32,
                self.fb_h as u32,
                0,
                0,
                0,
                self.fb_h as u32,
                self.fb.as_ptr() as *const _,
                &bmi,
                DIB_RGB_COLORS,
            );
            let _ = ReleaseDC(Some(hwnd), hdc);
        }
    }
}

#[inline]
fn edge(ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    (cx - ax) * (by - ay) - (cy - ay) * (bx - ax)
}

#[inline]
fn sample_bilinear(tex: &Texture, u: f32, v: f32) -> Color32 {
    let fx = (u * tex.w as f32 - 0.5).clamp(0.0, (tex.w - 1) as f32);
    let fy = (v * tex.h as f32 - 0.5).clamp(0.0, (tex.h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(tex.w - 1);
    let y1 = (y0 + 1).min(tex.h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let c00 = tex.pixels[y0 * tex.w + x0];
    let c10 = tex.pixels[y0 * tex.w + x1];
    let c01 = tex.pixels[y1 * tex.w + x0];
    let c11 = tex.pixels[y1 * tex.w + x1];
    let lerp = |a: u8, b: u8, c: u8, d: u8| -> u8 {
        let top = a as f32 + (b as f32 - a as f32) * tx;
        let bot = c as f32 + (d as f32 - c as f32) * tx;
        (top + (bot - top) * ty).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_premultiplied(
        lerp(c00.r(), c10.r(), c01.r(), c11.r()),
        lerp(c00.g(), c10.g(), c01.g(), c11.g()),
        lerp(c00.b(), c10.b(), c01.b(), c11.b()),
        lerp(c00.a(), c10.a(), c01.a(), c11.a()),
    )
}

fn configure_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(0x0E, 0x0E, 0x10);
    visuals.window_fill = Color32::from_rgb(0x15, 0x15, 0x18);
    visuals.extreme_bg_color = Color32::from_rgb(0x0E, 0x0E, 0x10);
    visuals.faint_bg_color = Color32::from_rgb(0x18, 0x18, 0x1C);
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(0x15, 0x15, 0x18);
    visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(0xF1, 0xF1, 0xF4);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x27, 0x27, 0x2C));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x1E, 0x1E, 0x22);
    visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(0xF1, 0xF1, 0xF4);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x27, 0x27, 0x2C));
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x28, 0x28, 0x2F);
    visuals.widgets.hovered.fg_stroke.color = Color32::WHITE;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x3F, 0x3F, 0x48));
    visuals.widgets.active.bg_fill = Color32::from_rgb(0x30, 0x30, 0x38);
    visuals.widgets.active.fg_stroke.color = Color32::WHITE;
    visuals.selection.bg_fill = Color32::from_rgb(0x3F, 0x3F, 0x4A);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0xA1, 0xA1, 0xAA));
    ctx.set_visuals(visuals);
}

fn apply_cursor(icon: CursorIcon) {
    let id = match icon {
        CursorIcon::PointingHand => IDC_HAND,
        CursorIcon::Text => IDC_IBEAM,
        _ => IDC_ARROW,
    };
    unsafe {
        if let Ok(c) = LoadCursorW(None, id) {
            SetCursor(Some(c));
        }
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
            "a" => Some(Key::A),
            "c" => Some(Key::C),
            "d" => Some(Key::D),
            "l" => Some(Key::L),
            "p" => Some(Key::P),
            "r" => Some(Key::R),
            "v" => Some(Key::V),
            "x" => Some(Key::X),
            "z" => Some(Key::Z),
            "1" => Some(Key::Num1),
            "2" => Some(Key::Num2),
            "3" => Some(Key::Num3),
            "," => Some(Key::Comma),
            _ => None,
        },
        _ => None,
    }
}

fn get_clipboard() -> Option<String> {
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

fn set_clipboard(text: &str) {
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
                let _ = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0)));
            }
        }
        let _ = CloseClipboard();
    }
}
