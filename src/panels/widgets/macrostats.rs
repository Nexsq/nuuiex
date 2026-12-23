use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::{Box, Color, Gradient, Modifier, Style, conf::Config};

use super::{DeckWidget, MacroCtx, SettingDef, SettingKind, WidgetCtx, WidgetDescriptor};

const SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "macrostats_icons",
        label: "Icons",
        kind: SettingKind::Bool(false),
    },
    SettingDef {
        key: "macrostats_edit_name",
        label: "Edit Show Name",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_edit_err",
        label: "Edit Errors",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_edit_err_style",
        label: "Edit Errors Style",
        kind: SettingKind::Choice {
            options: &["text", "chart", "both"],
            default: "chart",
        },
    },
    SettingDef {
        key: "macrostats_edit_created",
        label: "Edit Show Created",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_edit_lines",
        label: "Edit Show Lines",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_edit_code",
        label: "Edit Show Code",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_run_name",
        label: "Run Show Name",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_run_elapsed",
        label: "Run Show Elapsed",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_run_cpu",
        label: "Run Show CPU",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_lib_name",
        label: "Lib Show Name",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_lib_created",
        label: "Lib Show Created",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_lib_size",
        label: "Lib Show Size",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_lib_status",
        label: "Lib Show Status",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "macrostats_err_chart_len",
        label: "Err Chart Length",
        kind: SettingKind::Int {
            default: 6,
            min: 4,
            max: 16,
        },
    },
    SettingDef {
        key: "macrostats_err_chart_num",
        label: "Err Chart Numbers",
        kind: SettingKind::Bool(true),
    },
];

pub const DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: "macrostats",
    category: "Macrostats",
    settings: SETTINGS,
    create: create_widget,
};

fn create_widget() -> std::boxed::Box<dyn DeckWidget> {
    std::boxed::Box::new(MacrostatsState::new())
}

struct ProcCpuSampler {
    primed: bool,
    last_sample: Instant,
    cached_cpu: f32,
    #[cfg(target_os = "linux")]
    prev_total: u64,
    #[cfg(target_os = "linux")]
    prev_proc: u64,
    #[cfg(target_os = "windows")]
    prev_sys: u64,
    #[cfg(target_os = "windows")]
    prev_proc: u64,
}

impl ProcCpuSampler {
    fn new() -> Self {
        Self {
            primed: false,
            last_sample: Instant::now(),
            cached_cpu: 0.0,
            #[cfg(target_os = "linux")]
            prev_total: 0,
            #[cfg(target_os = "linux")]
            prev_proc: 0,
            #[cfg(target_os = "windows")]
            prev_sys: 0,
            #[cfg(target_os = "windows")]
            prev_proc: 0,
        }
    }

    fn reset(&mut self) {
        self.primed = false;
        self.cached_cpu = 0.0;
    }

    fn sample(&mut self) -> f32 {
        let now = Instant::now();
        if self.primed && now.duration_since(self.last_sample) < Duration::from_secs(1) {
            return self.cached_cpu;
        }
        self.last_sample = now;

        #[cfg(target_os = "linux")]
        {
            let mut total_time = 0u64;
            if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
                if let Some(line) = stat.lines().next() {
                    let mut parts = line.split_whitespace();
                    let _ = parts.next();
                    for part in parts.take(8) {
                        total_time += part.parse::<u64>().unwrap_or(0);
                    }
                }
            }

            let mut proc_time = 0u64;
            if let Ok(pstat) = std::fs::read_to_string("/proc/self/stat") {
                let mut parts = pstat.split_whitespace();
                let utime: u64 = parts.nth(13).and_then(|s| s.parse().ok()).unwrap_or(0);
                let stime: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                proc_time = utime + stime;
            }

            if self.primed {
                let total_d = total_time.saturating_sub(self.prev_total);
                let proc_d = proc_time.saturating_sub(self.prev_proc);
                if total_d > 0 {
                    self.cached_cpu = ((proc_d as f32 * 100.0) / total_d as f32).min(100.0);
                }
            } else {
                self.primed = true;
                self.cached_cpu = 0.0;
            }
            self.prev_total = total_time;
            self.prev_proc = proc_time;
        }

        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::System::Threading::{
                GetCurrentProcess, GetProcessTimes, GetSystemTimes,
            };

            unsafe {
                let mut idle = std::mem::zeroed();
                let mut kernel = std::mem::zeroed();
                let mut user = std::mem::zeroed();
                if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
                    let kernel_time =
                        (kernel.dwHighDateTime as u64) << 32 | (kernel.dwLowDateTime as u64);
                    let user_time =
                        (user.dwHighDateTime as u64) << 32 | (user.dwLowDateTime as u64);
                    let sys_time = kernel_time + user_time;

                    let mut c_time = std::mem::zeroed();
                    let mut e_time = std::mem::zeroed();
                    let mut k_time = std::mem::zeroed();
                    let mut u_time = std::mem::zeroed();
                    let mut proc_time = 0u64;
                    if GetProcessTimes(
                        GetCurrentProcess(),
                        &mut c_time,
                        &mut e_time,
                        &mut k_time,
                        &mut u_time,
                    ) != 0
                    {
                        let proc_k =
                            (k_time.dwHighDateTime as u64) << 32 | (k_time.dwLowDateTime as u64);
                        let proc_u =
                            (u_time.dwHighDateTime as u64) << 32 | (u_time.dwLowDateTime as u64);
                        proc_time = proc_k + proc_u;
                    }

                    if self.primed {
                        let sys_diff = sys_time.saturating_sub(self.prev_sys);
                        let proc_diff = proc_time.saturating_sub(self.prev_proc);
                        if sys_diff > 0 {
                            self.cached_cpu =
                                ((proc_diff as f32 * 100.0) / sys_diff as f32).min(100.0);
                        }
                    } else {
                        self.primed = true;
                        self.cached_cpu = 0.0;
                    }
                    self.prev_sys = sys_time;
                    self.prev_proc = proc_time;
                }
            }
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            self.primed = true;
            self.cached_cpu = 0.0;
        }

        self.cached_cpu
    }
}

pub struct MacrostatsState {
    pub last_hash: u64,
    pub last_sec: u64,
    pub cached_created: String,
    pub cached_size: String,
    pub last_path: Option<PathBuf>,
    cached_lines: usize,
    cached_loc: usize,
    proc_cpu: ProcCpuSampler,
    cfg_icons: bool,
    cfg_edit_name: bool,
    cfg_edit_err: bool,
    cfg_edit_err_style: String,
    cfg_edit_created: bool,
    cfg_edit_lines: bool,
    cfg_edit_code: bool,
    cfg_run_name: bool,
    cfg_run_elapsed: bool,
    cfg_run_cpu: bool,
    cfg_lib_name: bool,
    cfg_lib_created: bool,
    cfg_lib_size: bool,
    cfg_lib_status: bool,
    cfg_err_chart_len: usize,
    cfg_err_chart_num: bool,
    cfg_divider: bool,
}

impl MacrostatsState {
    pub fn new() -> Self {
        Self {
            last_hash: 0,
            last_sec: 0,
            cached_created: String::new(),
            cached_size: String::new(),
            last_path: None,
            cached_lines: 0,
            cached_loc: 0,
            proc_cpu: ProcCpuSampler::new(),
            cfg_icons: false,
            cfg_edit_name: true,
            cfg_edit_err: true,
            cfg_edit_err_style: "chart".to_string(),
            cfg_edit_created: true,
            cfg_edit_lines: true,
            cfg_edit_code: true,
            cfg_run_name: true,
            cfg_run_elapsed: true,
            cfg_run_cpu: true,
            cfg_lib_name: true,
            cfg_lib_created: true,
            cfg_lib_size: true,
            cfg_lib_status: true,
            cfg_err_chart_len: 6,
            cfg_err_chart_num: true,
            cfg_divider: false,
        }
    }

    fn get_meta(&mut self, path: &Path) {
        if self.last_path.as_deref() == Some(path) && !self.cached_created.is_empty() {
            return;
        }
        self.cached_created.clear();
        self.cached_size.clear();
        if let Ok(meta) = std::fs::metadata(path) {
            let created = meta.created().or_else(|_| meta.modified()).ok();
            if let Some(c) = created {
                let datetime: chrono::DateTime<chrono::Local> = c.into();
                let _ = write!(
                    &mut self.cached_created,
                    "{}",
                    datetime.format("%Y-%m-%d %H:%M")
                );
            } else {
                self.cached_created.push_str("Unknown");
            }

            let size = meta.len();
            if size < 1024 {
                let _ = write!(&mut self.cached_size, "{} B", size);
            } else if size < 1024 * 1024 {
                let _ = write!(&mut self.cached_size, "{:.1} KB", size as f64 / 1024.0);
            } else {
                let _ = write!(&mut self.cached_size, "{:.2} MB", size as f64 / 1048576.0);
            }
        } else {
            self.cached_created.push_str("Unknown");
            self.cached_size.push_str("0 B");
        }
        self.last_path = Some(path.to_path_buf());
    }
}

impl DeckWidget for MacrostatsState {
    fn id(&self) -> &'static str {
        "macrostats"
    }

    fn height(&self, _config: &Config) -> u16 {
        3
    }

    fn sync_config(&mut self, config: &Config) {
        self.cfg_icons = config.widget_bool("macrostats_icons", false);
        self.cfg_edit_name = config.widget_bool("macrostats_edit_name", true);
        self.cfg_edit_err = config.widget_bool("macrostats_edit_err", true);
        self.cfg_edit_err_style.clear();
        self.cfg_edit_err_style
            .push_str(config.widget_str("macrostats_edit_err_style", "chart"));
        self.cfg_edit_created = config.widget_bool("macrostats_edit_created", true);
        self.cfg_edit_lines = config.widget_bool("macrostats_edit_lines", true);
        self.cfg_edit_code = config.widget_bool("macrostats_edit_code", true);
        self.cfg_run_name = config.widget_bool("macrostats_run_name", true);
        self.cfg_run_elapsed = config.widget_bool("macrostats_run_elapsed", true);
        self.cfg_run_cpu = config.widget_bool("macrostats_run_cpu", true);
        self.cfg_lib_name = config.widget_bool("macrostats_lib_name", true);
        self.cfg_lib_created = config.widget_bool("macrostats_lib_created", true);
        self.cfg_lib_size = config.widget_bool("macrostats_lib_size", true);
        self.cfg_lib_status = config.widget_bool("macrostats_lib_status", true);
        self.cfg_err_chart_len = config
            .widget_int("macrostats_err_chart_len", 6)
            .clamp(4, 16);
        self.cfg_err_chart_num = config.widget_bool("macrostats_err_chart_num", true);
        self.cfg_divider = config.widget_bool("monitor_divider", false);
    }

    fn set_active(&mut self, active: bool) {
        if !active {
            self.proc_cpu.reset();
        }
    }

    fn tick(&mut self, ctx: &WidgetCtx) -> bool {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        ctx.config.version.hash(&mut hasher);
        let mut current_sec = 0;

        match &ctx.macro_ctx {
            MacroCtx::None => {
                0u8.hash(&mut hasher);
                self.proc_cpu.reset();
            }
            MacroCtx::Library {
                name,
                path,
                is_running,
            } => {
                1u8.hash(&mut hasher);
                name.hash(&mut hasher);
                path.hash(&mut hasher);
                is_running.hash(&mut hasher);
                self.get_meta(path);
                self.proc_cpu.reset();
            }
            MacroCtx::Editing {
                name,
                path,
                lines,
                errors,
            } => {
                2u8.hash(&mut hasher);
                let line_count = lines.len();
                let loc = lines.iter().filter(|l| !l.trim().is_empty()).count();
                self.cached_lines = line_count;
                self.cached_loc = loc;
                name.hash(&mut hasher);
                path.hash(&mut hasher);
                line_count.hash(&mut hasher);
                loc.hash(&mut hasher);
                errors.hash(&mut hasher);
                if let Some(p) = path {
                    self.get_meta(p);
                }
                self.proc_cpu.reset();
            }
            MacroCtx::Running { name, start_time } => {
                3u8.hash(&mut hasher);
                name.hash(&mut hasher);
                current_sec = start_time.elapsed().as_secs();
                current_sec.hash(&mut hasher);
                let cpu_usage = if self.cfg_run_cpu {
                    self.proc_cpu.sample()
                } else {
                    0.0
                };
                cpu_usage.to_bits().hash(&mut hasher);
            }
        }

        let new_hash = hasher.finish();
        if new_hash != self.last_hash || current_sec != self.last_sec {
            self.last_hash = new_hash;
            self.last_sec = current_sec;
            true
        } else {
            false
        }
    }

    fn draw(&self, b: &mut Box, ctx: &WidgetCtx) {
        if b.width == 0 || b.height == 0 {
            return;
        }

        let theme = ctx.theme;
        let bg_none = Gradient::Solid(Color::None);
        let key_color = theme.color_or("macrostats_key", Gradient::Solid(Color::Blue));
        let val_color = theme.color_or("macrostats_val", Gradient::Solid(Color::Magenta));
        let err_color = theme.color_or(
            "macrostats_err",
            Gradient::Linear([Color::Green, Color::Yellow, Color::Red, Color::None], 3),
        );
        let divider_color = theme.color_or("monitor_divider", Gradient::Solid(Color::Gray));

        let mut line0: Vec<(char, Style)> = Vec::with_capacity(64);
        let mut line1: Vec<(char, Style)> = Vec::new();

        let gap_str = if self.cfg_icons { "   " } else { "     " };
        let push_gap = |l: &mut Vec<(char, Style)>| {
            if !l.is_empty() {
                push_text(l, gap_str, &bg_none, &bg_none, Modifier::None);
            }
        };

        match &ctx.macro_ctx {
            MacroCtx::Editing {
                name,
                path: _,
                lines: _,
                errors,
            } => {
                if self.cfg_edit_name {
                    let lbl = if self.cfg_icons { "■ " } else { "File: " };
                    push_text(&mut line0, lbl, &key_color, &bg_none, Modifier::Bold);
                    push_text(&mut line0, name, &val_color, &bg_none, Modifier::None);
                }

                let show_err_text = self.cfg_edit_err
                    && (self.cfg_edit_err_style == "text" || self.cfg_edit_err_style == "both");
                let show_err_chart = self.cfg_edit_err
                    && (self.cfg_edit_err_style == "chart" || self.cfg_edit_err_style == "both");

                let push_chart = |target_line: &mut Vec<(char, Style)>| {
                    let chart_len = self.cfg_err_chart_len.clamp(4, 16);
                    let err_str = errors.to_string();
                    let num_len = err_str.chars().count();
                    let display_len = num_len.min(chart_len);
                    let active_idx = (*errors).min(chart_len.saturating_sub(1));

                    let start_idx = if active_idx + num_len > chart_len {
                        chart_len.saturating_sub(num_len)
                    } else {
                        active_idx
                    };
                    let end_idx = start_idx + display_len;

                    let mut num_chars = err_str.chars();
                    for i in 0..chart_len {
                        if i >= start_idx && i < end_idx && self.cfg_err_chart_num {
                            target_line.push((
                                num_chars.next().unwrap_or(' '),
                                Style {
                                    fg: Color::Black,
                                    bg: err_color.color_at(i, chart_len),
                                    md: Modifier::None,
                                },
                            ));
                        } else if i == active_idx && !self.cfg_err_chart_num {
                            target_line.push((
                                '█',
                                Style {
                                    fg: err_color.color_at(i, chart_len),
                                    bg: Color::None,
                                    md: Modifier::None,
                                },
                            ));
                        } else {
                            target_line.push((
                                '█',
                                Style {
                                    fg: err_color.color_at(i, chart_len),
                                    bg: Color::None,
                                    md: Modifier::Dim,
                                },
                            ));
                        }
                    }
                };

                let mut err_chart_align_idx = 0;

                if show_err_text || show_err_chart {
                    push_gap(&mut line0);
                    err_chart_align_idx = line0.len();

                    let lbl = if self.cfg_icons { "× " } else { "Errors: " };
                    push_text(&mut line0, lbl, &key_color, &bg_none, Modifier::Bold);

                    if show_err_text {
                        push_text(
                            &mut line0,
                            &errors.to_string(),
                            &val_color,
                            &bg_none,
                            Modifier::None,
                        );
                    } else if show_err_chart {
                        push_chart(&mut line0);
                    }
                }

                if self.cfg_edit_created && self.last_path.is_some() {
                    push_gap(&mut line0);
                    let lbl = if self.cfg_icons { "○ " } else { "Created: " };
                    push_text(&mut line0, lbl, &key_color, &bg_none, Modifier::Bold);
                    push_text(
                        &mut line0,
                        &self.cached_created,
                        &val_color,
                        &bg_none,
                        Modifier::None,
                    );
                }

                if self.cfg_edit_lines {
                    push_gap(&mut line0);
                    let lbl = if self.cfg_icons { "≡ " } else { "Lines: " };
                    push_text(&mut line0, lbl, &key_color, &bg_none, Modifier::Bold);
                    push_text(
                        &mut line0,
                        &self.cached_lines.to_string(),
                        &val_color,
                        &bg_none,
                        Modifier::None,
                    );
                }

                if self.cfg_edit_code {
                    push_gap(&mut line0);
                    let lbl = if self.cfg_icons { "≡ " } else { "Code: " };
                    push_text(&mut line0, lbl, &key_color, &bg_none, Modifier::Bold);
                    push_text(
                        &mut line0,
                        &self.cached_loc.to_string(),
                        &val_color,
                        &bg_none,
                        Modifier::None,
                    );
                }

                if self.cfg_edit_err && self.cfg_edit_err_style == "both" {
                    line1.resize(
                        line0.len(),
                        (
                            ' ',
                            Style {
                                fg: Color::None,
                                bg: Color::None,
                                md: Modifier::None,
                            },
                        ),
                    );

                    let mut chart_cells = Vec::new();
                    push_chart(&mut chart_cells);

                    for (i, cell) in chart_cells.into_iter().enumerate() {
                        if err_chart_align_idx + i < line1.len() {
                            line1[err_chart_align_idx + i] = cell;
                        } else {
                            line1.push(cell);
                        }
                    }

                    while line0.len() < line1.len() {
                        line0.push((
                            ' ',
                            Style {
                                fg: Color::None,
                                bg: Color::None,
                                md: Modifier::None,
                            },
                        ));
                    }
                    while line1.len() < line0.len() {
                        line1.push((
                            ' ',
                            Style {
                                fg: Color::None,
                                bg: Color::None,
                                md: Modifier::None,
                            },
                        ));
                    }
                }
            }
            MacroCtx::None => {
                let lbl = if self.cfg_icons { "▶ " } else { "Status: " };
                push_text(&mut line0, lbl, &key_color, &bg_none, Modifier::Bold);
                push_text(&mut line0, "Idle", &val_color, &bg_none, Modifier::None);
            }
            MacroCtx::Library {
                name,
                path: _,
                is_running,
            } => {
                let mut add_item = |k: &str, v: &str, show: bool| {
                    if !show {
                        return;
                    }
                    if !line0.is_empty() {
                        let sep = if self.cfg_divider { "  |  " } else { "   " };
                        push_text(&mut line0, sep, &divider_color, &bg_none, Modifier::None);
                    }
                    push_text(&mut line0, k, &key_color, &bg_none, Modifier::Bold);
                    push_text(&mut line0, v, &val_color, &bg_none, Modifier::None);
                };

                add_item(
                    if self.cfg_icons { "■ " } else { "Name: " },
                    name,
                    self.cfg_lib_name,
                );
                add_item(
                    if self.cfg_icons { "○ " } else { "Created: " },
                    &self.cached_created,
                    self.cfg_lib_created,
                );
                add_item(
                    if self.cfg_icons { "▣ " } else { "Size: " },
                    &self.cached_size,
                    self.cfg_lib_size,
                );
                let status = if *is_running { "Running" } else { "Stopped" };
                add_item(
                    if self.cfg_icons { "▶ " } else { "Status: " },
                    status,
                    self.cfg_lib_status,
                );
            }
            MacroCtx::Running {
                name,
                start_time: _,
            } => {
                let mut add_item = |k: &str, v: &str, show: bool| {
                    if !show {
                        return;
                    }
                    if !line0.is_empty() {
                        let sep = if self.cfg_divider { "  |  " } else { "   " };
                        push_text(&mut line0, sep, &divider_color, &bg_none, Modifier::None);
                    }
                    push_text(&mut line0, k, &key_color, &bg_none, Modifier::Bold);
                    push_text(&mut line0, v, &val_color, &bg_none, Modifier::None);
                };

                add_item(
                    if self.cfg_icons { "▶ " } else { "Running: " },
                    name,
                    self.cfg_run_name,
                );
                let mins = self.last_sec / 60;
                let secs = self.last_sec % 60;
                let hours = mins / 60;
                let time_str = if hours > 0 {
                    format!("{:02}:{:02}:{:02}", hours, mins % 60, secs)
                } else {
                    format!("{:02}:{:02}", mins, secs)
                };
                add_item(
                    if self.cfg_icons { "○ " } else { "Elapsed: " },
                    &time_str,
                    self.cfg_run_elapsed,
                );
                add_item(
                    if self.cfg_icons { "◈ " } else { "CPU: " },
                    &format!("{:.1}%", self.proc_cpu.cached_cpu),
                    self.cfg_run_cpu,
                );
            }
        }

        let inner_w = b.width.saturating_sub(b.padding * 2);
        let inner_h = b.height.saturating_sub(b.padding * 2);

        let total_lines = match (line0.is_empty(), line1.is_empty()) {
            (true, true) => 0,
            (false, true) => 1,
            (true, false) => 1,
            (false, false) => 2,
        };
        if total_lines == 0 {
            return;
        }

        let start_y = (inner_h.saturating_sub(total_lines) + 1) / 2 + b.padding;
        let max_x = b.width.saturating_sub(b.padding);
        let max_y = b.height.saturating_sub(b.padding);

        let mut draw_line = |line_idx: u16, line: Vec<(char, Style)>| {
            let line_len = line.len() as u16;
            let start_x = inner_w.saturating_sub(line_len) / 2 + b.padding;
            let y = start_y + line_idx;
            if y < max_y {
                for (i, (c, style)) in line.into_iter().enumerate() {
                    let cx = start_x + i as u16;
                    if cx < max_x {
                        b.put_cell(crate::Cell::new(c, style), cx, y);
                    }
                }
            }
        };

        let mut idx = 0;
        if !line0.is_empty() {
            draw_line(idx, line0);
            idx += 1;
        }
        if !line1.is_empty() {
            draw_line(idx, line1);
        }
    }
}

fn push_text(
    cells: &mut Vec<(char, Style)>,
    text: &str,
    fg: &Gradient,
    bg: &Gradient,
    md: Modifier,
) {
    let len = text.chars().count();
    for (i, c) in text.chars().enumerate() {
        cells.push((
            c,
            Style {
                fg: fg.color_at(i, len),
                bg: bg.color_at(i, len),
                md,
            },
        ));
    }
}
