use std::fmt::Write as _;

use chrono::Local;

use crate::{Box, Color, Gradient, Modifier, Style, conf::Config};

use super::{DeckWidget, SettingDef, SettingKind, WidgetCtx, WidgetDescriptor};

const DIGITS: [[&str; 3]; 11] = [
    ["▄▄▄", "█ █", "█▄█"],
    [" ▄▄", "  █", "  █"],
    ["▄▄▄", "▄▄█", "█▄▄"],
    ["▄▄▄", " ▄█", "▄▄█"],
    ["▄ ▄", "█▄█", "  █"],
    ["▄▄▄", "█▄▄", "▄▄█"],
    ["▄▄▄", "█▄▄", "█▄█"],
    ["▄▄▄", "  █", "  █"],
    ["▄▄▄", "█▄█", "█▄█"],
    ["▄▄▄", "█▄█", "▄▄█"],
    [" ", "▀", "▀"],
];

const SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "clock_date",
        label: "Date",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "clock_date_style",
        label: "Date Style",
        kind: SettingKind::Choice {
            options: &["eu", "us", "clean", "mon name", "rfc 2822"],
            default: "rfc 2822",
        },
    },
    SettingDef {
        key: "clock_mode",
        label: "Mode",
        kind: SettingKind::Choice {
            options: &["small", "big"],
            default: "big",
        },
    },
    SettingDef {
        key: "clock_position",
        label: "Position",
        kind: SettingKind::Choice {
            options: &["left", "mid", "right"],
            default: "right",
        },
    },
    SettingDef {
        key: "clock_format",
        label: "Format",
        kind: SettingKind::Choice {
            options: &["12h", "24h"],
            default: "24h",
        },
    },
    SettingDef {
        key: "clock_seconds",
        label: "Show Seconds",
        kind: SettingKind::Bool(true),
    },
];

pub const DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: "clock",
    category: "Clock",
    settings: SETTINGS,
    create: create_widget,
};

fn create_widget() -> std::boxed::Box<dyn DeckWidget> {
    std::boxed::Box::new(ClockState::new())
}

pub struct ClockState {
    pub last_time: String,
    pub last_date: String,
    time_buf: String,
    date_buf: String,
    last_epoch_sec: i64,
    pub last_term_w: u16,
    pub last_term_h: u16,
    last_config_ver: u64,
    cfg_date: bool,
    cfg_date_style: String,
    cfg_mode: String,
    cfg_position: String,
    cfg_format: String,
    cfg_seconds: bool,
}

impl ClockState {
    pub fn new() -> Self {
        Self {
            last_time: String::new(),
            last_date: String::new(),
            time_buf: String::with_capacity(16),
            date_buf: String::with_capacity(24),
            last_epoch_sec: i64::MIN,
            last_term_w: 0,
            last_term_h: 0,
            last_config_ver: 0,
            cfg_date: true,
            cfg_date_style: "rfc 2822".to_string(),
            cfg_mode: "big".to_string(),
            cfg_position: "right".to_string(),
            cfg_format: "24h".to_string(),
            cfg_seconds: true,
        }
    }
}

impl DeckWidget for ClockState {
    fn id(&self) -> &'static str {
        "clock"
    }

    fn height(&self, _config: &Config) -> u16 {
        3
    }

    fn sync_config(&mut self, config: &Config) {
        self.cfg_date = config.widget_bool("clock_date", true);
        self.cfg_date_style.clear();
        self.cfg_date_style
            .push_str(config.widget_str("clock_date_style", "rfc 2822"));
        self.cfg_mode.clear();
        self.cfg_mode
            .push_str(config.widget_str("clock_mode", "big"));
        self.cfg_position.clear();
        self.cfg_position
            .push_str(config.widget_str("clock_position", "right"));
        self.cfg_format.clear();
        self.cfg_format
            .push_str(config.widget_str("clock_format", "24h"));
        self.cfg_seconds = config.widget_bool("clock_seconds", true);
    }

    fn tick(&mut self, ctx: &WidgetCtx) -> bool {
        let now = Local::now();
        let now_sec = now.timestamp();
        let config_ver = ctx.config.version;

        if now_sec == self.last_epoch_sec
            && self.last_term_w == ctx.term_w
            && self.last_term_h == ctx.term_h
            && self.last_config_ver == config_ver
        {
            return false;
        }

        self.last_epoch_sec = now_sec;

        let is_12h = self.cfg_format == "12h";
        self.time_buf.clear();
        let time_fmt = match (self.cfg_seconds, is_12h) {
            (true, true) => "%I:%M:%S %p",
            (false, true) => "%I:%M %p",
            (true, false) => "%H:%M:%S",
            (false, false) => "%H:%M",
        };
        let _ = write!(&mut self.time_buf, "{}", now.format(time_fmt));

        self.date_buf.clear();
        if self.cfg_date {
            let date_fmt = match self.cfg_date_style.as_str() {
                "eu" => "%d/%m/%Y",
                "us" => "%m/%d/%Y",
                "clean" => "%d %m %Y",
                "mon name" => "%b %d, %Y",
                "rfc 2822" => "%a, %d %b %Y",
                _ => "",
            };
            if !date_fmt.is_empty() {
                let _ = write!(&mut self.date_buf, "{}", now.format(date_fmt));
            }
        }

        if self.last_time != self.time_buf
            || self.last_date != self.date_buf
            || self.last_term_w != ctx.term_w
            || self.last_term_h != ctx.term_h
            || self.last_config_ver != config_ver
        {
            self.last_time.clear();
            self.last_time.push_str(&self.time_buf);
            self.last_date.clear();
            self.last_date.push_str(&self.date_buf);
            self.last_term_w = ctx.term_w;
            self.last_term_h = ctx.term_h;
            self.last_config_ver = config_ver;
            true
        } else {
            false
        }
    }

    fn draw(&self, b: &mut Box, ctx: &WidgetCtx) {
        if b.width == 0 || b.height == 0 {
            return;
        }

        let time_color = ctx
            .theme
            .color_or("clock_time_color", Gradient::Solid(Color::Green));
        let date_color = ctx
            .theme
            .color_or("clock_date_color", Gradient::Solid(Color::Cyan));

        let time_str = &self.last_time;
        let date_str = &self.last_date;

        let is_big = self.cfg_mode == "big";

        let mut time_w = 0;
        if is_big {
            let mut first = true;
            for c in time_str.chars() {
                if !first {
                    time_w += 1;
                }
                first = false;
                match c {
                    '0'..='9' => time_w += DIGITS[(c as u8 - b'0') as usize][0].chars().count(),
                    ':' => time_w += DIGITS[10][0].chars().count(),
                    ' ' => time_w += 0,
                    _ => time_w += 1,
                }
            }
        } else {
            time_w = time_str.chars().count();
        }

        let date_w = date_str.chars().count();
        let spacing = if date_w > 0 { 2 } else { 0 };

        let total_w = time_w + spacing + date_w;
        let inner_w = b.width.saturating_sub(b.padding * 2);

        let start_x = match self.cfg_position.as_str() {
            "mid" => inner_w.saturating_sub(total_w as u16) / 2,
            "right" => inner_w.saturating_sub(total_w as u16 + 2),
            _ => 2,
        };

        let inner_h = b.height.saturating_sub(b.padding * 2);
        let item_h = if is_big { 3 } else { 1 };
        let start_y = inner_h.saturating_sub(item_h) / 2;

        let (time_x, date_x) = if self.cfg_position == "right" {
            (start_x + date_w as u16 + spacing as u16, start_x)
        } else {
            (start_x, start_x + time_w as u16 + spacing as u16)
        };

        if date_w > 0 {
            let date_y = if is_big { start_y + 2 } else { start_y };
            b.insert_text(
                date_str,
                date_x as i16,
                date_y as i16,
                false,
                date_color,
                Gradient::Solid(Color::None),
                Modifier::None,
            );
        }

        if is_big {
            let mut curr_x = time_x;
            for c in time_str.chars() {
                match c {
                    '0'..='9' => {
                        let digit_idx = (c as u8 - b'0') as usize;
                        let lines = DIGITS[digit_idx];
                        let w = lines[0].chars().count() as u16;

                        for dy in 0..3 {
                            let part = lines[dy as usize];
                            for (dx, ch) in part.chars().enumerate() {
                                if ch == ' ' {
                                    continue;
                                }
                                let local_x = curr_x + dx as u16;
                                let screen_x = local_x + b.padding;
                                let screen_y = start_y + dy + b.padding;

                                if screen_x < b.width && screen_y < b.height {
                                    let fg =
                                        time_color.color_at((local_x - time_x) as usize, time_w);
                                    b.put_cell(
                                        crate::Cell::new(
                                            ch,
                                            Style {
                                                fg,
                                                bg: Color::None,
                                                md: Modifier::None,
                                            },
                                        ),
                                        screen_x,
                                        screen_y,
                                    );
                                }
                            }
                        }
                        curr_x += w + 1;
                    }
                    ':' => {
                        let lines = DIGITS[10];
                        let w = lines[0].chars().count() as u16;

                        for dy in 0..3 {
                            let part = lines[dy as usize];
                            for (dx, ch) in part.chars().enumerate() {
                                if ch == ' ' {
                                    continue;
                                }
                                let local_x = curr_x + dx as u16;
                                let screen_x = local_x + b.padding;
                                let screen_y = start_y + dy + b.padding;

                                if screen_x < b.width && screen_y < b.height {
                                    let fg =
                                        time_color.color_at((local_x - time_x) as usize, time_w);
                                    b.put_cell(
                                        crate::Cell::new(
                                            ch,
                                            Style {
                                                fg,
                                                bg: Color::None,
                                                md: Modifier::None,
                                            },
                                        ),
                                        screen_x,
                                        screen_y,
                                    );
                                }
                            }
                        }
                        curr_x += w + 1;
                    }
                    ' ' => {
                        curr_x += 1;
                    }
                    _ => {
                        let local_x = curr_x;
                        let screen_x = local_x + b.padding;
                        let screen_y = start_y + 2 + b.padding;

                        if screen_x < b.width && screen_y < b.height {
                            let fg = time_color.color_at((local_x - time_x) as usize, time_w);
                            b.put_cell(
                                crate::Cell::new(
                                    c,
                                    Style {
                                        fg,
                                        bg: Color::None,
                                        md: Modifier::None,
                                    },
                                ),
                                screen_x,
                                screen_y,
                            );
                        }
                        curr_x += 2;
                    }
                }
            }
        } else {
            b.insert_text(
                time_str,
                time_x as i16,
                start_y as i16,
                false,
                time_color,
                Gradient::Solid(Color::None),
                Modifier::None,
            );
        }
    }
}
