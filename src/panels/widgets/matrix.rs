use crate::{Box, Color, Gradient, Modifier, conf::Config};

use super::{DeckWidget, SettingDef, SettingKind, WidgetCtx, WidgetDescriptor};

const CHARS: &[char] = &[
    'ﾊ', 'ﾐ', 'ﾋ', 'ｰ', 'ｳ', 'ｼ', 'ﾅ', 'ﾓ', 'ﾆ', 'ｻ', 'ﾜ', 'ﾂ', 'ｵ', 'ﾘ', 'ｱ', 'ﾎ', 'ﾃ', 'ﾏ', 'ｹ',
    'ﾒ', 'ｴ', 'ｶ', 'ｷ', 'ﾑ', 'ﾕ', 'ﾗ', 'ｾ', 'ﾈ', 'ｽ', 'ﾀ', 'ﾇ', 'ﾍ', '0', '1', '2', '3', '4', '5',
    '6', '7', '8', '9', 'Z', 'X', 'C', 'V', 'B', 'N', 'M', '=', '*', '+', '-', '<', '>',
];

const SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "matrix_height",
        label: "Height",
        kind: SettingKind::Int {
            default: 3,
            min: 2,
            max: 32,
        },
    },
    SettingDef {
        key: "matrix_density",
        label: "Density",
        kind: SettingKind::Int {
            default: 75,
            min: 1,
            max: 200,
        },
    },
    SettingDef {
        key: "matrix_dim_ratio",
        label: "Dim Ratio",
        kind: SettingKind::Int {
            default: 35,
            min: 0,
            max: 100,
        },
    },
    SettingDef {
        key: "matrix_speed",
        label: "Speed",
        kind: SettingKind::Float {
            default: 1.0,
            min: 0.1,
            max: 5.0,
        },
    },
    SettingDef {
        key: "matrix_direction",
        label: "Direction",
        kind: SettingKind::Choice {
            options: &["down", "up", "left", "right"],
            default: "down",
        },
    },
    SettingDef {
        key: "matrix_min_length",
        label: "Min Length",
        kind: SettingKind::Int {
            default: 5,
            min: 2,
            max: 64,
        },
    },
    SettingDef {
        key: "matrix_max_length",
        label: "Max Length",
        kind: SettingKind::Int {
            default: 20,
            min: 2,
            max: 64,
        },
    },
];

pub const DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: "matrix",
    category: "Matrix",
    settings: SETTINGS,
    create: create_widget,
};

fn create_widget() -> std::boxed::Box<dyn DeckWidget> {
    std::boxed::Box::new(MatrixState::new())
}

struct Rng(u32);

impl Rng {
    #[inline(always)]
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.0
    }

    #[inline(always)]
    fn next_idx(&mut self, max: usize) -> usize {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) as usize) % max
    }
}

pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub length: usize,
    pub chars: Vec<char>,
    pub dimmed: bool,
}

pub struct MatrixState {
    rng: Rng,
    pub drops: Vec<Drop>,
    pub last_w: u16,
    pub last_h: u16,
    pub last_density: usize,
    pub last_dir: String,
    cfg_height: usize,
    cfg_density: usize,
    cfg_dim_ratio: usize,
    cfg_speed: f32,
    cfg_direction: String,
    cfg_min_length: usize,
    cfg_max_length: usize,
}

impl MatrixState {
    pub fn new() -> Self {
        Self {
            rng: Rng(1337),
            drops: Vec::new(),
            last_w: 0,
            last_h: 0,
            last_density: 0,
            last_dir: String::new(),
            cfg_height: 3,
            cfg_density: 75,
            cfg_dim_ratio: 35,
            cfg_speed: 1.0,
            cfg_direction: "down".to_string(),
            cfg_min_length: 5,
            cfg_max_length: 20,
        }
    }

    fn init_drop(&mut self, w: u16, h: u16) -> Drop {
        let mut drop = Drop {
            x: 0.0,
            y: 0.0,
            speed: 0.0,
            length: 0,
            chars: Vec::with_capacity(self.cfg_max_length.max(self.cfg_min_length)),
            dimmed: false,
        };
        reset_drop(
            &mut self.rng,
            &mut drop,
            w,
            h,
            &self.cfg_direction,
            self.cfg_speed,
            self.cfg_min_length,
            self.cfg_max_length,
            self.cfg_dim_ratio,
        );

        match self.cfg_direction.as_str() {
            "left" | "right" => {
                drop.x = self.rng.next_f32() * w as f32;
            }
            _ => {
                drop.y = self.rng.next_f32() * h as f32;
            }
        }
        drop
    }
}

fn reset_drop(
    rng: &mut Rng,
    drop: &mut Drop,
    w: u16,
    h: u16,
    dir: &str,
    speed: f32,
    min_l: usize,
    max_l: usize,
    dim_ratio: usize,
) {
    match dir {
        "up" => {
            drop.x = rng.next_idx(w as usize) as f32;
            drop.y = h as f32 + rng.next_f32() * h as f32 + 5.0;
        }
        "left" => {
            drop.x = w as f32 + rng.next_f32() * w as f32 + 5.0;
            drop.y = rng.next_idx(h as usize) as f32;
        }
        "right" => {
            drop.x = -(rng.next_f32() * w as f32) - 5.0;
            drop.y = rng.next_idx(h as usize) as f32;
        }
        _ => {
            drop.x = rng.next_idx(w as usize) as f32;
            drop.y = -(rng.next_f32() * h as f32) - 5.0;
        }
    }

    let base_speed = 0.5 + rng.next_f32() * 1.5;
    drop.speed = base_speed * speed;

    let eff_max = max_l.max(min_l);
    drop.length = min_l + rng.next_idx(eff_max - min_l + 1);
    drop.dimmed = rng.next_idx(100) < dim_ratio;

    drop.chars.clear();
    for _ in 0..drop.length {
        drop.chars.push(CHARS[rng.next_idx(CHARS.len())]);
    }
}

impl DeckWidget for MatrixState {
    fn id(&self) -> &'static str {
        "matrix"
    }

    fn height(&self, config: &Config) -> u16 {
        config.widget_int("matrix_height", 3).clamp(2, 32) as u16
    }

    fn sync_config(&mut self, config: &Config) {
        self.cfg_height = config.widget_int("matrix_height", 3).clamp(2, 32);
        self.cfg_density = config.widget_int("matrix_density", 75).clamp(1, 200);
        self.cfg_dim_ratio = config.widget_int("matrix_dim_ratio", 35).clamp(0, 100);
        self.cfg_speed = config.widget_float("matrix_speed", 1.0).clamp(0.1, 5.0);
        self.cfg_direction.clear();
        self.cfg_direction
            .push_str(config.widget_str("matrix_direction", "down"));
        self.cfg_min_length = config.widget_int("matrix_min_length", 5).clamp(2, 64);
        self.cfg_max_length = config.widget_int("matrix_max_length", 20).clamp(2, 64);
    }

    fn tick(&mut self, ctx: &WidgetCtx) -> bool {
        let w = ctx.deck_w;
        let h = ctx.deck_h;
        if w == 0 || h == 0 {
            return false;
        }

        let area = (w as usize) * (h as usize);
        let target_drops = ((area * self.cfg_density) / 1000).clamp(1, 2048);

        if self.last_w != w
            || self.last_h != h
            || self.last_density != self.cfg_density
            || self.last_dir != self.cfg_direction
        {
            self.last_w = w;
            self.last_h = h;
            self.last_density = self.cfg_density;
            self.last_dir.clear();
            self.last_dir.push_str(&self.cfg_direction);

            self.drops.clear();
            self.drops.reserve(target_drops);
            for _ in 0..target_drops {
                let drop = self.init_drop(w, h);
                self.drops.push(drop);
            }
        }

        let w_f32 = w as f32;
        let h_f32 = h as f32;
        let dir = self.cfg_direction.as_str();
        let speed = self.cfg_speed;
        let min_l = self.cfg_min_length;
        let max_l = self.cfg_max_length;
        let dim_ratio = self.cfg_dim_ratio;

        for drop in &mut self.drops {
            match dir {
                "up" => drop.y -= drop.speed,
                "left" => drop.x -= drop.speed,
                "right" => drop.x += drop.speed,
                _ => drop.y += drop.speed,
            }

            if self.rng.next_idx(5) == 0 && !drop.chars.is_empty() {
                let idx = self.rng.next_idx(drop.chars.len());
                drop.chars[idx] = CHARS[self.rng.next_idx(CHARS.len())];
            }

            let respawn = match dir {
                "up" => drop.y + (drop.length as f32) < 0.0,
                "left" => drop.x + (drop.length as f32) < 0.0,
                "right" => drop.x - (drop.length as f32) > w_f32,
                _ => drop.y - (drop.length as f32) > h_f32,
            };

            if respawn {
                reset_drop(
                    &mut self.rng,
                    drop,
                    w,
                    h,
                    dir,
                    speed,
                    min_l,
                    max_l,
                    dim_ratio,
                );
            }
        }

        true
    }

    fn draw(&self, b: &mut Box, ctx: &WidgetCtx) {
        if b.width == 0 || b.height == 0 {
            return;
        }

        let head_grad = match ctx.theme.color("matrix_head_color") {
            Some(g) if g != Gradient::Solid(Color::None) => g,
            _ => Gradient::Solid(Color::White),
        };

        let body_grad = match ctx.theme.color("matrix_body_color") {
            Some(g) if g != Gradient::Solid(Color::None) => g,
            _ => ctx
                .theme
                .color_or("keyview_color", Gradient::Solid(Color::BrightGreen)),
        };

        let b_width = b.width as i32;
        let b_height = b.height as i32;
        let head_color = head_grad.color_at(0, 1);
        let dir = self.cfg_direction.as_str();

        match dir {
            "up" => {
                for drop in &self.drops {
                    let head_x = drop.x as i32;
                    let head_y = drop.y as i32;
                    let length = drop.length;
                    let head_md = if drop.dimmed {
                        Modifier::None
                    } else {
                        Modifier::Bold
                    };
                    let body_md = if drop.dimmed {
                        Modifier::Dim
                    } else {
                        Modifier::None
                    };

                    for dy in 0..length {
                        let sy = head_y + dy as i32;
                        if head_x >= 0 && head_x < b_width && sy >= 0 && sy < b_height {
                            let target_idx = (sy as usize) * (b_width as usize) + (head_x as usize);
                            let (fg, md) = if dy == 0 {
                                (head_color, head_md)
                            } else {
                                (body_grad.color_at(dy, length), body_md)
                            };
                            let cell = &mut b.grid[target_idx];
                            cell.c = drop.chars[dy];
                            cell.s.fg = fg;
                            cell.s.md = md;
                            cell.ext_len = 0;
                            cell.width = 1;
                        }
                    }
                }
            }
            "left" => {
                for drop in &self.drops {
                    let head_x = drop.x as i32;
                    let head_y = drop.y as i32;
                    let length = drop.length;
                    let head_md = if drop.dimmed {
                        Modifier::None
                    } else {
                        Modifier::Bold
                    };
                    let body_md = if drop.dimmed {
                        Modifier::Dim
                    } else {
                        Modifier::None
                    };

                    for dy in 0..length {
                        let sx = head_x + dy as i32;
                        if sx >= 0 && sx < b_width && head_y >= 0 && head_y < b_height {
                            let target_idx = (head_y as usize) * (b_width as usize) + (sx as usize);
                            let (fg, md) = if dy == 0 {
                                (head_color, head_md)
                            } else {
                                (body_grad.color_at(dy, length), body_md)
                            };
                            let cell = &mut b.grid[target_idx];
                            cell.c = drop.chars[dy];
                            cell.s.fg = fg;
                            cell.s.md = md;
                            cell.ext_len = 0;
                            cell.width = 1;
                        }
                    }
                }
            }
            "right" => {
                for drop in &self.drops {
                    let head_x = drop.x as i32;
                    let head_y = drop.y as i32;
                    let length = drop.length;
                    let head_md = if drop.dimmed {
                        Modifier::None
                    } else {
                        Modifier::Bold
                    };
                    let body_md = if drop.dimmed {
                        Modifier::Dim
                    } else {
                        Modifier::None
                    };

                    for dy in 0..length {
                        let sx = head_x - dy as i32;
                        if sx >= 0 && sx < b_width && head_y >= 0 && head_y < b_height {
                            let target_idx = (head_y as usize) * (b_width as usize) + (sx as usize);
                            let (fg, md) = if dy == 0 {
                                (head_color, head_md)
                            } else {
                                (body_grad.color_at(dy, length), body_md)
                            };
                            let cell = &mut b.grid[target_idx];
                            cell.c = drop.chars[dy];
                            cell.s.fg = fg;
                            cell.s.md = md;
                            cell.ext_len = 0;
                            cell.width = 1;
                        }
                    }
                }
            }
            _ => {
                for drop in &self.drops {
                    let head_x = drop.x as i32;
                    let head_y = drop.y as i32;
                    let length = drop.length;
                    let head_md = if drop.dimmed {
                        Modifier::None
                    } else {
                        Modifier::Bold
                    };
                    let body_md = if drop.dimmed {
                        Modifier::Dim
                    } else {
                        Modifier::None
                    };

                    for dy in 0..length {
                        let sy = head_y - dy as i32;
                        if head_x >= 0 && head_x < b_width && sy >= 0 && sy < b_height {
                            let target_idx = (sy as usize) * (b_width as usize) + (head_x as usize);
                            let (fg, md) = if dy == 0 {
                                (head_color, head_md)
                            } else {
                                (body_grad.color_at(dy, length), body_md)
                            };
                            let cell = &mut b.grid[target_idx];
                            cell.c = drop.chars[dy];
                            cell.s.fg = fg;
                            cell.s.md = md;
                            cell.ext_len = 0;
                            cell.width = 1;
                        }
                    }
                }
            }
        }
    }
}
