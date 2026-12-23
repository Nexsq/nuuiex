pub mod clock;
pub mod cozy;
pub mod keyvis;
pub mod macrostats;
pub mod matrix;
pub mod monitor;

use std::borrow::Cow;
use std::fmt;
use std::path::Path;
use std::time::Instant;

use crate::{Box, Key, conf::Config, theme::themecore::Theme};

#[derive(Debug, Clone)]
pub enum WidgetValue {
    Bool(bool),
    Int(usize),
    Float(f32),
    String(String),
}

impl fmt::Display for WidgetValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(b) => write!(f, "{}", b),
            Self::Int(v) => write!(f, "{}", v),
            Self::Float(v) => write!(f, "{}", v),
            Self::String(s) => write!(f, "{}", s),
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum SettingKind {
    Bool(bool),
    Int {
        default: usize,
        min: usize,
        max: usize,
    },
    Float {
        default: f32,
        min: f32,
        max: f32,
    },
    IntChoice {
        options: &'static [usize],
        default: usize,
    },
    Choice {
        options: &'static [&'static str],
        default: &'static str,
    },
    Text {
        default: &'static str,
    },
    Char {
        default: char,
    },
}

impl SettingKind {
    pub fn default_value(&self) -> WidgetValue {
        match self {
            Self::Bool(b) => WidgetValue::Bool(*b),
            Self::Int { default, .. } => WidgetValue::Int(*default),
            Self::Float { default, .. } => WidgetValue::Float(*default),
            Self::IntChoice { default, .. } => WidgetValue::Int(*default),
            Self::Choice { default, .. } => WidgetValue::String((*default).to_string()),
            Self::Text { default } => WidgetValue::String((*default).to_string()),
            Self::Char { default } => WidgetValue::String(default.to_string()),
        }
    }

    pub fn parse(&self, raw: &str) -> Option<WidgetValue> {
        match self {
            Self::Bool(_) => raw.parse::<bool>().ok().map(WidgetValue::Bool),
            Self::Int { min, max, .. } => raw
                .parse::<usize>()
                .ok()
                .map(|v| WidgetValue::Int(v.clamp(*min, *max))),
            Self::Float { min, max, .. } => raw
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|v| WidgetValue::Float(v.clamp(*min, *max))),
            Self::IntChoice { options, .. } => {
                let parsed = raw.parse::<usize>().ok()?;
                let min = *options.iter().min()?;
                let max = *options.iter().max()?;
                let clamped = parsed.clamp(min, max);
                if options.contains(&clamped) {
                    Some(WidgetValue::Int(clamped))
                } else {
                    options
                        .iter()
                        .min_by_key(|&&o| o.abs_diff(clamped))
                        .copied()
                        .map(WidgetValue::Int)
                }
            }
            Self::Choice { .. } | Self::Text { .. } => Some(WidgetValue::String(raw.to_string())),
            Self::Char { .. } => raw
                .chars()
                .next()
                .map(|c| WidgetValue::String(c.to_ascii_lowercase().to_string())),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SettingDef {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: SettingKind,
}

pub enum MacroCtx<'a> {
    None,
    Library {
        name: Cow<'a, str>,
        path: &'a Path,
        is_running: bool,
    },
    Editing {
        name: Cow<'a, str>,
        path: Option<&'a Path>,
        lines: &'a [String],
        errors: usize,
    },
    Running {
        name: Cow<'a, str>,
        start_time: Instant,
    },
}

pub struct WidgetCtx<'a> {
    pub term_w: u16,
    pub term_h: u16,
    pub deck_w: u16,
    pub deck_h: u16,
    pub config: &'a Config,
    pub theme: &'a Theme,
    pub macro_ctx: MacroCtx<'a>,
}

pub trait DeckWidget {
    fn id(&self) -> &'static str;
    fn height(&self, config: &Config) -> u16;
    fn sync_config(&mut self, _config: &Config) {}
    fn set_active(&mut self, _active: bool) {}
    fn on_key(&mut self, _key: &Key, _ctx: &WidgetCtx) {}
    fn tick(&mut self, _ctx: &WidgetCtx) -> bool {
        false
    }
    fn draw(&self, b: &mut Box, ctx: &WidgetCtx);
}

pub struct WidgetDescriptor {
    pub id: &'static str,
    pub category: &'static str,
    pub settings: &'static [SettingDef],
    pub create: fn() -> std::boxed::Box<dyn DeckWidget>,
}

pub const REGISTRY: &[WidgetDescriptor] = &[
    keyvis::DESCRIPTOR,
    monitor::DESCRIPTOR,
    clock::DESCRIPTOR,
    macrostats::DESCRIPTOR,
    matrix::DESCRIPTOR,
    cozy::DESCRIPTOR,
];

pub fn registry() -> &'static [WidgetDescriptor] {
    REGISTRY
}

pub fn find_descriptor(id: &str) -> Option<&'static WidgetDescriptor> {
    REGISTRY.iter().find(|d| d.id == id)
}

pub fn find_setting_def(key: &str) -> Option<&'static SettingDef> {
    for desc in REGISTRY {
        for def in desc.settings {
            if def.key == key {
                return Some(def);
            }
        }
    }
    None
}

pub struct DeckManager {
    widgets: Vec<std::boxed::Box<dyn DeckWidget>>,
    active_idx: Option<usize>,
    synced_deck: bool,
    synced_mode: String,
    synced_config_version: u64,
    last_dims: (u16, u16, u16, u16),
    needs_init_tick: bool,
}

impl DeckManager {
    pub fn new(config: &Config) -> Self {
        let mut widgets: Vec<std::boxed::Box<dyn DeckWidget>> = Vec::with_capacity(REGISTRY.len());
        for desc in REGISTRY {
            let mut w = (desc.create)();
            w.sync_config(config);
            widgets.push(w);
        }

        let active_idx = if config.deck {
            widgets.iter().position(|w| w.id() == config.deck_mode)
        } else {
            None
        };

        if let Some(idx) = active_idx {
            widgets[idx].set_active(true);
        }

        Self {
            widgets,
            active_idx,
            synced_deck: config.deck,
            synced_mode: config.deck_mode.clone(),
            synced_config_version: config.version,
            last_dims: (0, 0, 0, 0),
            needs_init_tick: true,
        }
    }

    pub fn sync(&mut self, config: &Config) {
        if config.version != self.synced_config_version {
            for w in &mut self.widgets {
                w.sync_config(config);
            }
            self.synced_config_version = config.version;
            self.needs_init_tick = true;
        }

        if config.deck != self.synced_deck || config.deck_mode != self.synced_mode {
            let new_idx = if config.deck {
                self.widgets.iter().position(|w| w.id() == config.deck_mode)
            } else {
                None
            };

            if new_idx != self.active_idx {
                if let Some(old) = self.active_idx {
                    self.widgets[old].set_active(false);
                }
                if let Some(new) = new_idx {
                    self.widgets[new].set_active(true);
                }
                self.active_idx = new_idx;
                self.needs_init_tick = true;
            }

            self.synced_deck = config.deck;
            self.synced_mode.clear();
            self.synced_mode.push_str(&config.deck_mode);
        }
    }

    pub fn prepare(&mut self, ctx: &WidgetCtx) {
        self.sync(ctx.config);
        let dims = (ctx.term_w, ctx.term_h, ctx.deck_w, ctx.deck_h);
        if self.needs_init_tick || dims != self.last_dims {
            self.needs_init_tick = false;
            self.last_dims = dims;
            if let Some(idx) = self.active_idx {
                let _ = self.widgets[idx].tick(ctx);
            }
        }
    }

    pub fn deck_height(&self, config: &Config, header_h: u16) -> u16 {
        if !config.deck {
            return 0;
        }
        if let Some(w) = self.widgets.iter().find(|w| w.id() == config.deck_mode) {
            w.height(config)
        } else {
            header_h
        }
    }

    pub fn active_widget(&self) -> Option<&dyn DeckWidget> {
        self.active_idx.map(|i| self.widgets[i].as_ref())
    }

    pub fn on_key(&mut self, key: &Key, ctx: &WidgetCtx) {
        if *key == Key::None {
            return;
        }
        self.sync(ctx.config);
        if let Some(idx) = self.active_idx {
            self.widgets[idx].on_key(key, ctx);
        }
    }

    pub fn tick(&mut self, ctx: &WidgetCtx) -> bool {
        self.sync(ctx.config);
        self.needs_init_tick = false;
        self.last_dims = (ctx.term_w, ctx.term_h, ctx.deck_w, ctx.deck_h);
        if let Some(idx) = self.active_idx {
            self.widgets[idx].tick(ctx)
        } else {
            false
        }
    }
}
