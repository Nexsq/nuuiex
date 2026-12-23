use std::hash::{Hash, Hasher};
use std::time::Instant;

use crate::{Box, Cell, Color, Gradient, Modifier, Style, conf::Config, theme::themecore::Theme};

use super::{DeckWidget, SettingDef, SettingKind, WidgetCtx, WidgetDescriptor};

const BRAILLE_BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

const CLASSIC_PALETTE: [(u8, u8, u8); 5] = [
    (240, 78, 78),
    (245, 194, 58),
    (60, 148, 245),
    (56, 200, 122),
    (242, 102, 168),
];

const SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "cozy_height",
        label: "Height",
        kind: SettingKind::Int {
            default: 3,
            min: 2,
            max: 8,
        },
    },
    SettingDef {
        key: "cozy_frequency",
        label: "Frequency",
        kind: SettingKind::Int {
            default: 5,
            min: 1,
            max: 8,
        },
    },
    SettingDef {
        key: "cozy_color",
        label: "Color",
        kind: SettingKind::Choice {
            options: &[
                "classic", "theme", "warm", "icy", "pastel", "rainbow", "red", "yellow", "blue",
                "green", "pink", "orange", "cyan", "purple", "white",
            ],
            default: "classic",
        },
    },
    SettingDef {
        key: "cozy_anim_speed",
        label: "Anim Speed",
        kind: SettingKind::Float {
            default: 1.0,
            min: 0.0,
            max: 4.0,
        },
    },
    SettingDef {
        key: "cozy_anim_mode",
        label: "Anim Mode",
        kind: SettingKind::Choice {
            options: &[
                "twinkle",
                "wave",
                "chase",
                "sparkle",
                "breath",
                "alternating",
                "random",
            ],
            default: "twinkle",
        },
    },
    SettingDef {
        key: "cozy_color_speed",
        label: "Color Speed",
        kind: SettingKind::Float {
            default: 0.0,
            min: 0.0,
            max: 4.0,
        },
    },
    SettingDef {
        key: "cozy_color_mode",
        label: "Color Mode",
        kind: SettingKind::Choice {
            options: &["shift", "step", "wave", "sync", "random", "hue"],
            default: "shift",
        },
    },
    SettingDef {
        key: "cozy_wire_style",
        label: "Wire Style",
        kind: SettingKind::Choice {
            options: &["arch", "wave", "straight", "none"],
            default: "arch",
        },
    },
    SettingDef {
        key: "cozy_bulb_style",
        label: "Bulb Style",
        kind: SettingKind::Choice {
            options: &["round", "small", "square", "diamond"],
            default: "round",
        },
    },
    SettingDef {
        key: "cozy_glow",
        label: "Glow",
        kind: SettingKind::Float {
            default: 0.5,
            min: 0.0,
            max: 1.0,
        },
    },
];

pub const DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: "cozy",
    category: "Cozy",
    settings: SETTINGS,
    create: create_widget,
};

fn create_widget() -> std::boxed::Box<dyn DeckWidget> {
    std::boxed::Box::new(CozyState::new())
}

pub struct CozyState {
    pub anim_phase: f64,
    pub color_phase: f64,
    pub last_tick: Instant,
    pub last_hash: u64,
    cfg_height: usize,
    cfg_frequency: usize,
    cfg_color: String,
    cfg_anim_speed: f32,
    cfg_anim_mode: String,
    cfg_color_speed: f32,
    cfg_color_mode: String,
    cfg_wire_style: String,
    cfg_bulb_style: String,
    cfg_glow: f32,
}

impl CozyState {
    pub fn new() -> Self {
        Self {
            anim_phase: 0.0,
            color_phase: 0.0,
            last_tick: Instant::now(),
            last_hash: 0,
            cfg_height: 3,
            cfg_frequency: 5,
            cfg_color: "classic".to_string(),
            cfg_anim_speed: 1.0,
            cfg_anim_mode: "twinkle".to_string(),
            cfg_color_speed: 0.0,
            cfg_color_mode: "shift".to_string(),
            cfg_wire_style: "arch".to_string(),
            cfg_bulb_style: "round".to_string(),
            cfg_glow: 0.5,
        }
    }
}

impl DeckWidget for CozyState {
    fn id(&self) -> &'static str {
        "cozy"
    }

    fn height(&self, config: &Config) -> u16 {
        config.widget_int("cozy_height", 3).clamp(2, 8) as u16
    }

    fn sync_config(&mut self, config: &Config) {
        self.cfg_height = config.widget_int("cozy_height", 3).clamp(2, 8);
        self.cfg_frequency = config.widget_int("cozy_frequency", 5).clamp(1, 8);
        self.cfg_color.clear();
        self.cfg_color
            .push_str(config.widget_str("cozy_color", "classic"));
        self.cfg_anim_speed = config.widget_float("cozy_anim_speed", 1.0).clamp(0.0, 4.0);
        self.cfg_anim_mode.clear();
        self.cfg_anim_mode
            .push_str(config.widget_str("cozy_anim_mode", "twinkle"));
        self.cfg_color_speed = config.widget_float("cozy_color_speed", 0.0).clamp(0.0, 4.0);
        self.cfg_color_mode.clear();
        self.cfg_color_mode
            .push_str(config.widget_str("cozy_color_mode", "shift"));
        self.cfg_wire_style.clear();
        self.cfg_wire_style
            .push_str(config.widget_str("cozy_wire_style", "arch"));
        self.cfg_bulb_style.clear();
        self.cfg_bulb_style
            .push_str(config.widget_str("cozy_bulb_style", "round"));
        self.cfg_glow = config.widget_float("cozy_glow", 0.5).clamp(0.0, 1.0);
    }

    fn tick(&mut self, ctx: &WidgetCtx) -> bool {
        let w = ctx.deck_w;
        let h = ctx.deck_h;

        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        w.hash(&mut hasher);
        h.hash(&mut hasher);
        ctx.theme.name.hash(&mut hasher);
        self.cfg_height.hash(&mut hasher);
        self.cfg_frequency.hash(&mut hasher);
        self.cfg_color.hash(&mut hasher);
        self.cfg_anim_speed.to_bits().hash(&mut hasher);
        self.cfg_anim_mode.hash(&mut hasher);
        self.cfg_color_speed.to_bits().hash(&mut hasher);
        self.cfg_color_mode.hash(&mut hasher);
        self.cfg_wire_style.hash(&mut hasher);
        self.cfg_bulb_style.hash(&mut hasher);
        self.cfg_glow.to_bits().hash(&mut hasher);
        let new_hash = hasher.finish();

        let now = Instant::now();
        if new_hash != self.last_hash {
            self.last_hash = new_hash;
            self.last_tick = now;
            return true;
        }

        if w < 5 || h < 2 {
            return false;
        }

        if self.cfg_anim_speed <= 0.0 && self.cfg_color_speed <= 0.0 {
            return false;
        }

        let dt = now.duration_since(self.last_tick).as_secs_f64();
        if dt < 0.033 {
            return false;
        }

        self.last_tick = now;
        if self.cfg_anim_speed > 0.0 {
            self.anim_phase += dt * (self.cfg_anim_speed as f64);
        }
        if self.cfg_color_speed > 0.0 {
            self.color_phase += dt * (self.cfg_color_speed as f64) * 0.7;
        }
        true
    }

    fn draw(&self, b: &mut Box, ctx: &WidgetCtx) {
        let w = b.width as usize;
        let h = b.height as usize;

        if w < 5 || h < 2 {
            return;
        }

        let wire_style = self.cfg_wire_style.as_str();
        let has_wire = wire_style != "none";

        let swag_w: usize = match self.cfg_frequency.clamp(1, 8) {
            1 => 32,
            2 => 26,
            3 => 22,
            4 => 18,
            5 => 16,
            6 => 13,
            7 => 10,
            _ => 8,
        };
        let step = (swag_w / 2).max(4);
        let first_cx = step / 2;
        let max_wire_py: usize = if h <= 2 { 2 } else { (h - 2) * 4 - 1 };

        let palette = resolve_palette(&self.cfg_color, self.cfg_color_speed, ctx.theme);
        let mut bulbs = Vec::with_capacity(w / 4 + 2);

        let mut push_bulb = |cx: usize, idx: usize| {
            if cx < 1 || cx + 1 >= w {
                return;
            }
            let (wire_py, bulb_cy, stem_col) = if has_wire {
                let py_l = wire_py_at(cx * 2, wire_style, swag_w, step, first_cx, max_wire_py);
                let py_r = wire_py_at(cx * 2 + 1, wire_style, swag_w, step, first_cx, max_wire_py);
                let avg_py = (py_l + py_r) / 2;
                let stem = if py_r > py_l { 1 } else { 0 };
                (avg_py, avg_py / 4 + 1, stem)
            } else {
                let cy = if h <= 3 { 1 } else { 1 + ((idx * 3) % (h - 2)) };
                (0, cy, 0)
            };

            if bulb_cy < h {
                let rgb = bulb_color(
                    idx,
                    cx,
                    &palette,
                    self.cfg_color_speed,
                    &self.cfg_color_mode,
                    self.color_phase,
                );
                let intensity = bulb_intensity(
                    idx,
                    cx,
                    self.cfg_anim_speed,
                    &self.cfg_anim_mode,
                    self.anim_phase,
                );
                bulbs.push(Bulb {
                    cx,
                    cy: bulb_cy,
                    wire_py,
                    stem_col,
                    rgb,
                    intensity,
                });
            }
        };

        if wire_style == "arch" {
            let (u1, u2) = if swag_w <= 8 {
                (0.25_f32, 0.75_f32)
            } else if swag_w <= 10 {
                (0.28_f32, 0.72_f32)
            } else {
                (0.3125_f32, 0.6875_f32)
            };

            let mut swag_idx = 0;
            let mut idx = 0;
            loop {
                let base = swag_idx * swag_w;
                if base >= w {
                    break;
                }
                let c1 = base + (swag_w as f32 * u1).round() as usize;
                let c2 = base + (swag_w as f32 * u2).round() as usize;
                if c1 >= 1 && c1 + 1 < w {
                    push_bulb(c1, idx);
                    idx += 1;
                }
                if c2 != c1 && c2 >= 1 && c2 + 1 < w {
                    push_bulb(c2, idx);
                    idx += 1;
                }
                swag_idx += 1;
            }
        } else {
            let mut i = 0;
            loop {
                let cx = first_cx + i * step;
                if cx + 1 >= w {
                    break;
                }
                push_bulb(cx, i);
                i += 1;
            }
        }

        if bulbs.is_empty() {
            return;
        }

        let cell_count = w * h;
        let mut slots = vec![CellSlot::default(); cell_count];
        let mut wire_py_sub = if has_wire {
            vec![0u8; w * 2]
        } else {
            Vec::new()
        };

        if has_wire {
            let mut prev_py = wire_py_at(0, wire_style, swag_w, step, first_cx, max_wire_py);
            for sx in 0..(w * 2) {
                let py = wire_py_at(sx, wire_style, swag_w, step, first_cx, max_wire_py);
                wire_py_sub[sx] = py as u8;
                set_wire_dot(&mut slots, w, h, sx, py);

                if py > prev_py + 1 {
                    for mid_py in (prev_py + 1)..py {
                        set_wire_dot(&mut slots, w, h, sx, mid_py);
                    }
                } else if prev_py > py + 1 {
                    for mid_py in (py + 1)..prev_py {
                        set_wire_dot(&mut slots, w, h, sx.saturating_sub(1), mid_py);
                    }
                }
                prev_py = py;
            }

            for bulb in &bulbs {
                let socket_bottom = (bulb.cy - 1) * 4 + 3;
                let sx = bulb.cx * 2 + bulb.stem_col;
                let py_start = bulb.wire_py.min(socket_bottom);
                for py in py_start..=socket_bottom {
                    set_wire_dot(&mut slots, w, h, sx, py);
                }
            }
        }

        for bulb in &bulbs {
            let factor = 0.22 + 0.78 * bulb.intensity;
            let lit = Color::Rgb(
                (bulb.rgb.0 as f32 * factor).round().clamp(0.0, 255.0) as u8,
                (bulb.rgb.1 as f32 * factor).round().clamp(0.0, 255.0) as u8,
                (bulb.rgb.2 as f32 * factor).round().clamp(0.0, 255.0) as u8,
            );
            slots[bulb.cy * w + bulb.cx].bulb_color = Some(lit);
        }

        if self.cfg_glow > 0.01 {
            let glow_scale = self.cfg_glow.clamp(0.0, 1.0);
            let radius = 2.6 + 5.0 * glow_scale;
            let strength = 0.55 + 0.65 * glow_scale;

            let rx_cells = (radius / 2.0).ceil() as usize + 1;
            let ry_cells = (radius / 4.0).ceil() as usize + 1;
            let is_anim = self.cfg_anim_speed > 0.0;
            let shimmer_amp = if self.cfg_anim_mode == "sparkle" {
                0.16
            } else {
                0.06
            };
            let shimmer_freq = if self.cfg_anim_mode == "sparkle" {
                4.2
            } else {
                2.0
            };
            let phase_f = self.anim_phase as f32;

            for (bulb_idx, bulb) in bulbs.iter().enumerate() {
                let bx_sub = (bulb.cx as f32) * 2.0 + 0.5;
                let by_sub = (bulb.cy as f32) * 4.0 + 1.9;

                let cx_min = bulb.cx.saturating_sub(rx_cells);
                let cx_max = (bulb.cx + rx_cells).min(w - 1);
                let cy_min = bulb.cy.saturating_sub(ry_cells);
                let cy_max = (bulb.cy + ry_cells).min(h - 1);

                let (br, bg, bb) = bulb.rgb;
                let intensity = bulb.intensity;

                for cy in cy_min..=cy_max {
                    for cx in cx_min..=cx_max {
                        let idx = cy * w + cx;
                        if slots[idx].wire_mask != 0 || slots[idx].bulb_color.is_some() {
                            continue;
                        }

                        for dy in 0..4 {
                            let py = cy * 4 + dy;
                            for dx in 0..2 {
                                let px = cx * 2 + dx;
                                if has_wire && py <= wire_py_sub[px] as usize {
                                    continue;
                                }

                                let fdx = (px as f32) - bx_sub;
                                let fdy = ((py as f32) - by_sub) * 0.88;
                                let dist = (fdx * fdx + fdy * fdy).sqrt();
                                if dist >= radius {
                                    continue;
                                }

                                let t = dist / radius;
                                let falloff = (1.0 - t).powf(1.15);
                                let prob = falloff * (0.35 + 0.65 * intensity) * strength;

                                let checker = if ((px ^ py) & 1) == 0 { 0.0 } else { 0.28 };
                                let noise = hash01(px as u32, py as u32, bulb_idx as u32) * 0.62;
                                let shimmer = if is_anim {
                                    shimmer_amp
                                        * (phase_f * shimmer_freq
                                            + hash01(px as u32, py as u32, 7919)
                                                * std::f32::consts::TAU)
                                            .sin()
                                } else {
                                    0.0
                                };

                                let threshold = (checker + noise + shimmer).clamp(0.04, 0.96);
                                if prob > threshold {
                                    let dot_bright = (0.20 + 0.42 * falloff)
                                        * (0.25 + 0.75 * intensity)
                                        * strength;
                                    let slot = &mut slots[idx];
                                    slot.glow_mask |= BRAILLE_BITS[dx][dy];
                                    slot.glow_r += (br as f32) * dot_bright;
                                    slot.glow_g += (bg as f32) * dot_bright;
                                    slot.glow_b += (bb as f32) * dot_bright;
                                    slot.glow_w += dot_bright;
                                    if dot_bright > slot.glow_max_bright {
                                        slot.glow_max_bright = dot_bright;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let bulb_char = match self.cfg_bulb_style.as_str() {
            "small" => '•',
            "square" => '■',
            "diamond" => '◆',
            _ => '●',
        };

        let wire_grad = resolve_wire_gradient(ctx.theme);

        for cy in 0..h {
            for cx in 0..w {
                let slot = slots[cy * w + cx];
                if let Some(fg) = slot.bulb_color {
                    b.put_cell(
                        Cell::new(
                            bulb_char,
                            Style {
                                fg,
                                bg: Color::None,
                                md: Modifier::None,
                            },
                        ),
                        cx as u16,
                        cy as u16,
                    );
                } else if slot.wire_mask != 0 {
                    let ch = char::from_u32(0x2800 + slot.wire_mask as u32).unwrap_or(' ');
                    let fg = wire_grad.color_at(cx, w);
                    b.put_cell(
                        Cell::new(
                            ch,
                            Style {
                                fg,
                                bg: Color::None,
                                md: Modifier::None,
                            },
                        ),
                        cx as u16,
                        cy as u16,
                    );
                } else if slot.glow_mask != 0 && slot.glow_w > 0.0 {
                    let avg_r = slot.glow_r / slot.glow_w;
                    let avg_g = slot.glow_g / slot.glow_w;
                    let avg_b = slot.glow_b / slot.glow_w;
                    let fg = Color::Rgb(
                        (avg_r * slot.glow_max_bright).clamp(0.0, 255.0) as u8,
                        (avg_g * slot.glow_max_bright).clamp(0.0, 255.0) as u8,
                        (avg_b * slot.glow_max_bright).clamp(0.0, 255.0) as u8,
                    );
                    let ch = char::from_u32(0x2800 + slot.glow_mask as u32).unwrap_or(' ');
                    b.put_cell(
                        Cell::new(
                            ch,
                            Style {
                                fg,
                                bg: Color::None,
                                md: Modifier::None,
                            },
                        ),
                        cx as u16,
                        cy as u16,
                    );
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Bulb {
    cx: usize,
    cy: usize,
    wire_py: usize,
    stem_col: usize,
    rgb: (u8, u8, u8),
    intensity: f32,
}

#[derive(Clone, Copy, Default)]
struct CellSlot {
    bulb_color: Option<Color>,
    wire_mask: u8,
    glow_mask: u8,
    glow_r: f32,
    glow_g: f32,
    glow_b: f32,
    glow_w: f32,
    glow_max_bright: f32,
}

struct Palette {
    colors: [(u8, u8, u8); 8],
    len: usize,
}

impl Palette {
    fn empty() -> Self {
        Self {
            colors: [(255, 255, 255); 8],
            len: 0,
        }
    }

    fn from_slice(slice: &[(u8, u8, u8)]) -> Self {
        let mut colors = [(255, 255, 255); 8];
        let len = slice.len().min(8);
        colors[..len].copy_from_slice(&slice[..len]);
        Self { colors, len }
    }

    fn push(&mut self, c: Color) {
        if self.len >= 8 || c == Color::None || c == Color::Default {
            return;
        }
        if let Some(rgb) = c.to_rgb() {
            if !self.colors[..self.len].contains(&rgb) {
                self.colors[self.len] = rgb;
                self.len += 1;
            }
        }
    }
}

#[inline(always)]
fn hash01(a: u32, b: u32, c: u32) -> f32 {
    let mut h =
        a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

#[inline(always)]
fn lerp_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    (
        (a.0 as f32 * inv + b.0 as f32 * t).round() as u8,
        (a.1 as f32 * inv + b.1 as f32 * t).round() as u8,
        (a.2 as f32 * inv + b.2 as f32 * t).round() as u8,
    )
}

#[inline(always)]
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    (
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    )
}

#[inline(always)]
fn set_wire_dot(slots: &mut [CellSlot], w: usize, h: usize, px: usize, py: usize) {
    let cx = px / 2;
    let cy = py / 4;
    if cx < w && cy < h {
        slots[cy * w + cx].wire_mask |= BRAILLE_BITS[px & 1][py & 3];
    }
}

fn resolve_palette(color_name: &str, color_speed: f32, theme: &Theme) -> Palette {
    let has_color_anim = color_speed > 0.0;

    match color_name {
        "theme" => {
            let mut palette = Palette::empty();

            if let Some(lights_grad) = theme.color("cozy_lights_color") {
                match lights_grad {
                    Gradient::Solid(c) => palette.push(c),
                    Gradient::Linear(arr, count) => {
                        for c in arr.iter().take(count as usize) {
                            palette.push(*c);
                        }
                    }
                }
            }

            if palette.len == 0 {
                let fallbacks = [
                    theme.main_label,
                    theme.settings_selected,
                    theme.editor_functions,
                    theme.editor_strings,
                    theme.editor_keywords,
                    theme.editor_numbers,
                ];
                for grad in fallbacks {
                    palette.push(grad.color_at(0, 1));
                }
            }

            if palette.len == 0 {
                Palette::from_slice(&CLASSIC_PALETTE)
            } else {
                palette
            }
        }
        "warm" => Palette::from_slice(&[
            (255, 224, 168),
            (255, 190, 92),
            (245, 145, 58),
            (255, 240, 205),
        ]),
        "icy" => Palette::from_slice(&[
            (120, 208, 255),
            (85, 235, 245),
            (235, 246, 255),
            (148, 168, 255),
        ]),
        "pastel" => Palette::from_slice(&[
            (255, 155, 180),
            (255, 230, 140),
            (145, 235, 185),
            (145, 205, 255),
            (200, 165, 255),
        ]),
        "rainbow" => Palette::from_slice(&[
            (255, 68, 68),
            (255, 152, 48),
            (255, 222, 52),
            (60, 215, 112),
            (65, 155, 255),
            (185, 95, 255),
        ]),
        "red" => {
            if has_color_anim {
                Palette::from_slice(&[(240, 68, 68), (200, 36, 52), (255, 102, 88)])
            } else {
                Palette::from_slice(&[(240, 68, 68)])
            }
        }
        "yellow" => {
            if has_color_anim {
                Palette::from_slice(&[(245, 198, 52), (240, 168, 38), (255, 226, 96)])
            } else {
                Palette::from_slice(&[(245, 198, 52)])
            }
        }
        "blue" => {
            if has_color_anim {
                Palette::from_slice(&[(62, 145, 248), (45, 108, 230), (98, 186, 255)])
            } else {
                Palette::from_slice(&[(62, 145, 248)])
            }
        }
        "green" => {
            if has_color_anim {
                Palette::from_slice(&[(55, 205, 118), (38, 165, 95), (96, 235, 156)])
            } else {
                Palette::from_slice(&[(55, 205, 118)])
            }
        }
        "pink" => {
            if has_color_anim {
                Palette::from_slice(&[(245, 102, 172), (235, 72, 142), (255, 148, 200)])
            } else {
                Palette::from_slice(&[(245, 102, 172)])
            }
        }
        "orange" => {
            if has_color_anim {
                Palette::from_slice(&[(248, 140, 48), (225, 102, 34), (255, 172, 72)])
            } else {
                Palette::from_slice(&[(248, 140, 48)])
            }
        }
        "cyan" => {
            if has_color_anim {
                Palette::from_slice(&[(56, 215, 228), (40, 178, 198), (112, 240, 250)])
            } else {
                Palette::from_slice(&[(56, 215, 228)])
            }
        }
        "purple" => {
            if has_color_anim {
                Palette::from_slice(&[(175, 105, 248), (142, 78, 232), (206, 148, 255)])
            } else {
                Palette::from_slice(&[(175, 105, 248)])
            }
        }
        "white" => {
            if has_color_anim {
                Palette::from_slice(&[(245, 242, 235), (255, 226, 185), (222, 238, 255)])
            } else {
                Palette::from_slice(&[(245, 242, 235)])
            }
        }
        _ => Palette::from_slice(&CLASSIC_PALETTE),
    }
}

fn bulb_color(
    i: usize,
    cx: usize,
    palette: &Palette,
    color_speed: f32,
    color_mode: &str,
    color_phase: f64,
) -> (u8, u8, u8) {
    if color_speed <= 0.0 {
        return palette.colors[i % palette.len];
    }

    let t = color_phase as f32;
    match color_mode {
        "hue" => hsv_to_rgb((i as f32) * 0.14 + t * 0.25, 0.78, 0.96),
        "step" => {
            let step = t.floor() as usize;
            palette.colors[(i + step) % palette.len]
        }
        "wave" => {
            let n = palette.len as f32;
            let pos = ((cx as f32 / 14.0) - t).rem_euclid(n);
            let idx0 = pos.floor() as usize % palette.len;
            let idx1 = (idx0 + 1) % palette.len;
            lerp_rgb(palette.colors[idx0], palette.colors[idx1], pos.fract())
        }
        "sync" => {
            let n = palette.len as f32;
            let pos = t.rem_euclid(n);
            let idx0 = pos.floor() as usize % palette.len;
            let idx1 = (idx0 + 1) % palette.len;
            lerp_rgb(palette.colors[idx0], palette.colors[idx1], pos.fract())
        }
        "random" => {
            let step_f = t * 1.2 + (i as f32) * 0.31;
            let step0 = step_f.floor() as u32;
            let frac = step_f - step_f.floor();
            let smooth = frac * frac * (3.0 - 2.0 * frac);
            let idx0 = (hash01(i as u32, step0, 17) * palette.len as f32) as usize % palette.len;
            let idx1 = (hash01(i as u32, step0.wrapping_add(1), 17) * palette.len as f32) as usize
                % palette.len;
            lerp_rgb(palette.colors[idx0], palette.colors[idx1], smooth)
        }
        _ => {
            let n = palette.len as f32;
            let pos = ((i as f32) + t).rem_euclid(n);
            let idx0 = pos.floor() as usize % palette.len;
            let idx1 = (idx0 + 1) % palette.len;
            lerp_rgb(palette.colors[idx0], palette.colors[idx1], pos.fract())
        }
    }
}

fn bulb_intensity(i: usize, cx: usize, anim_speed: f32, anim_mode: &str, anim_phase: f64) -> f32 {
    if anim_speed <= 0.0 {
        return 1.0;
    }

    let t = anim_phase as f32;
    match anim_mode {
        "wave" => 0.5 + 0.5 * ((cx as f32) * 0.25 - t * 3.0).sin(),
        "chase" => {
            let pos = (i as f32 - t * 2.5).rem_euclid(3.0);
            let dist = pos.min(3.0 - pos).min(1.0);
            (1.0 - dist).powf(1.5)
        }
        "sparkle" => {
            let p = t * 4.5 + (i as f32) * 3.7;
            let wave = (0.5 + 0.5 * p.sin()) * (0.5 + 0.5 * (p * 1.618 + 1.2).cos());
            0.25 + 0.75 * wave
        }
        "breath" => 0.5 + 0.5 * (t * 1.5).sin(),
        "alternating" => {
            let wave = (t * 2.2).sin();
            let signed = if i % 2 == 0 { wave } else { -wave };
            0.5 + 0.5 * signed
        }
        "random" => {
            let step_f = t * 1.8 + (i as f32) * 0.37;
            let step0 = step_f.floor() as u32;
            let frac = step_f - step_f.floor();
            let smooth = frac * frac * (3.0 - 2.0 * frac);
            let b0 = hash01(i as u32, step0, 91);
            let b1 = hash01(i as u32, step0.wrapping_add(1), 91);
            b0 + (b1 - b0) * smooth
        }
        _ => {
            let freq = 1.6 + ((i * 7 + 3) % 5) as f32 * 0.22;
            let phase = (i as f32) * 2.39996;
            (0.5 + 0.5 * (t * freq + phase).sin()).powf(0.85)
        }
    }
}

#[inline(always)]
fn wire_py_at(
    sx: usize,
    style: &str,
    swag_w: usize,
    step: usize,
    first_cx: usize,
    max_wire_py: usize,
) -> usize {
    match style {
        "arch" => {
            let period_sub = (swag_w * 2) as f32;
            let u = ((sx as f32 - 0.5) / period_sub).rem_euclid(1.0);
            let sag = 0.5 * (1.0 - (std::f32::consts::TAU * u).cos());
            (sag * max_wire_py as f32).round() as usize
        }
        "wave" => {
            let eff_max = max_wire_py.saturating_sub(1).max(1);
            let period_sub = (step * 2) as f32;
            let offset_sub = (first_cx * 2) as f32 + 0.5;
            let u = ((sx as f32 - offset_sub) / period_sub + 0.5).rem_euclid(1.0);
            let sag = 0.5 * (1.0 - (std::f32::consts::TAU * u).cos());
            (sag * eff_max as f32).round() as usize
        }
        "straight" => 1usize.min(max_wire_py.saturating_sub(1)),
        _ => 0,
    }
}

fn resolve_wire_gradient(theme: &Theme) -> Gradient {
    if let Some(g) = theme.color("cozy_wire_color") {
        if g != Gradient::Solid(Color::None) && g != Gradient::Solid(Color::Default) {
            return g;
        }
    }
    if let Some(div) = theme.color("monitor_divider") {
        if div != Gradient::Solid(Color::None) && div != Gradient::Solid(Color::Default) {
            return div;
        }
    }
    Gradient::Solid(Color::Rgb(165, 170, 180))
}
