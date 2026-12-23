use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::{Box, Color, Gradient, Modifier, Style, conf::Config};

use super::{DeckWidget, SettingDef, SettingKind, WidgetCtx, WidgetDescriptor};

const SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "monitor_cpu",
        label: "CPU",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "monitor_gpu",
        label: "GPU",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "monitor_mem",
        label: "MEM",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "monitor_cpu_style",
        label: "CPU Style",
        kind: SettingKind::Choice {
            options: &["pct", "bar", "graph", "pctbar", "pctgraph"],
            default: "pctgraph",
        },
    },
    SettingDef {
        key: "monitor_gpu_style",
        label: "GPU Style",
        kind: SettingKind::Choice {
            options: &["pct", "bar", "graph", "pctbar", "pctgraph"],
            default: "pctgraph",
        },
    },
    SettingDef {
        key: "monitor_mem_style",
        label: "MEM Style",
        kind: SettingKind::Choice {
            options: &["pct", "used", "bar", "graph", "pctbar", "pctgraph"],
            default: "pctgraph",
        },
    },
    SettingDef {
        key: "monitor_term",
        label: "TERM",
        kind: SettingKind::Bool(true),
    },
    SettingDef {
        key: "monitor_bar",
        label: "Bar",
        kind: SettingKind::Bool(false),
    },
    SettingDef {
        key: "monitor_bar_style",
        label: "Bar Style",
        kind: SettingKind::Choice {
            options: &["background", "caps"],
            default: "background",
        },
    },
    SettingDef {
        key: "monitor_bar_width",
        label: "Bar Width",
        kind: SettingKind::Int {
            default: 8,
            min: 4,
            max: 16,
        },
    },
    SettingDef {
        key: "monitor_divider",
        label: "Divider",
        kind: SettingKind::Bool(false),
    },
    SettingDef {
        key: "monitor_icons",
        label: "Icons",
        kind: SettingKind::Bool(false),
    },
];

pub const DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: "monitor",
    category: "Monitor",
    settings: SETTINGS,
    create: create_widget,
};

fn create_widget() -> std::boxed::Box<dyn DeckWidget> {
    std::boxed::Box::new(MonitorState::new())
}

pub struct MonitorState {
    pub cpu: Arc<AtomicU8>,
    pub gpu: Arc<AtomicU8>,
    pub mem_used: Arc<AtomicU32>,
    pub mem_total: Arc<AtomicU32>,
    pub cpu_hist: Arc<Mutex<VecDeque<u8>>>,
    pub gpu_hist: Arc<Mutex<VecDeque<u8>>>,
    pub mem_hist: Arc<Mutex<VecDeque<u8>>>,
    pub tick_count: Arc<AtomicU32>,
    pub last_tick: u32,
    pub last_cpu: u8,
    pub last_gpu: u8,
    pub last_mem: u32,
    pub last_term_w: u16,
    pub last_term_h: u16,
    pub is_active: Arc<AtomicBool>,
    pub is_running: Arc<AtomicBool>,
    thread_handle: Option<thread::JoinHandle<()>>,
    cfg_cpu: bool,
    cfg_gpu: bool,
    cfg_mem: bool,
    cfg_term: bool,
    cfg_divider: bool,
    cfg_bar: bool,
    cfg_icons: bool,
    cfg_cpu_style: String,
    cfg_gpu_style: String,
    cfg_mem_style: String,
    cfg_bar_style: String,
    cfg_bar_width: usize,
}

impl MonitorState {
    pub fn new() -> Self {
        Self {
            cpu: Arc::new(AtomicU8::new(0)),
            gpu: Arc::new(AtomicU8::new(0)),
            mem_used: Arc::new(AtomicU32::new(0)),
            mem_total: Arc::new(AtomicU32::new(0)),
            cpu_hist: Arc::new(Mutex::new(VecDeque::from([0; 32]))),
            gpu_hist: Arc::new(Mutex::new(VecDeque::from([0; 32]))),
            mem_hist: Arc::new(Mutex::new(VecDeque::from([0; 32]))),
            tick_count: Arc::new(AtomicU32::new(0)),
            last_tick: 0,
            last_cpu: 255,
            last_gpu: 255,
            last_mem: u32::MAX,
            last_term_w: 0,
            last_term_h: 0,
            is_active: Arc::new(AtomicBool::new(false)),
            is_running: Arc::new(AtomicBool::new(true)),
            thread_handle: None,
            cfg_cpu: true,
            cfg_gpu: true,
            cfg_mem: true,
            cfg_term: true,
            cfg_divider: false,
            cfg_bar: false,
            cfg_icons: false,
            cfg_cpu_style: "pctgraph".to_string(),
            cfg_gpu_style: "pctgraph".to_string(),
            cfg_mem_style: "pctgraph".to_string(),
            cfg_bar_style: "background".to_string(),
            cfg_bar_width: 8,
        }
    }

    fn ensure_started(&mut self) {
        if self.thread_handle.is_some() {
            return;
        }

        let c_cpu = self.cpu.clone();
        let c_gpu = self.gpu.clone();
        let c_mem_used = self.mem_used.clone();
        let c_mem_total = self.mem_total.clone();
        let c_cpu_hist = self.cpu_hist.clone();
        let c_gpu_hist = self.gpu_hist.clone();
        let c_mem_hist = self.mem_hist.clone();
        let c_tick_count = self.tick_count.clone();
        let c_active = self.is_active.clone();
        let c_running = self.is_running.clone();

        let thread_handle = thread::spawn(move || {
            #[cfg(target_os = "linux")]
            let (mut prev_idle, mut prev_non_idle) = (0u64, 0u64);

            #[cfg(target_os = "windows")]
            let (mut prev_idle, mut prev_kernel, mut prev_user) = (0u64, 0u64, 0u64);

            let gpu_rx = start_gpu_monitor(c_active.clone(), c_running.clone());
            let mut last_gpu_val = 0;

            while c_running.load(Ordering::Relaxed) {
                if !c_active.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(200));
                    continue;
                }

                #[cfg(target_os = "linux")]
                let (cpu_val, mem_u, mem_t) = get_linux_metrics(&mut prev_idle, &mut prev_non_idle);

                #[cfg(target_os = "windows")]
                let (cpu_val, mem_u, mem_t) =
                    get_windows_metrics(&mut prev_idle, &mut prev_kernel, &mut prev_user);

                #[cfg(not(any(target_os = "linux", target_os = "windows")))]
                let (cpu_val, mem_u, mem_t) = (0, 0, 0);

                while let Ok(gpu_val) = gpu_rx.try_recv() {
                    last_gpu_val = gpu_val;
                }
                let gpu_val = last_gpu_val;

                c_cpu.store(cpu_val, Ordering::Relaxed);
                c_gpu.store(gpu_val, Ordering::Relaxed);
                c_mem_used.store(mem_u, Ordering::Relaxed);
                c_mem_total.store(mem_t, Ordering::Relaxed);

                {
                    let mut ch = c_cpu_hist.lock().unwrap();
                    if ch.len() >= 32 {
                        ch.pop_front();
                    }
                    ch.push_back(cpu_val);
                }
                {
                    let mut gh = c_gpu_hist.lock().unwrap();
                    if gh.len() >= 32 {
                        gh.pop_front();
                    }
                    gh.push_back(gpu_val);
                }
                {
                    let mut mh = c_mem_hist.lock().unwrap();
                    let mem_pct = if mem_t > 0 {
                        ((mem_u as u64 * 100) / mem_t as u64) as u8
                    } else {
                        0
                    };
                    if mh.len() >= 32 {
                        mh.pop_front();
                    }
                    mh.push_back(mem_pct);
                }

                c_tick_count.fetch_add(1, Ordering::Relaxed);

                for _ in 0..5 {
                    if !c_running.load(Ordering::Relaxed) || !c_active.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(200));
                }
            }
        });

        self.thread_handle = Some(thread_handle);
    }
}

impl Drop for MonitorState {
    fn drop(&mut self) {
        self.is_running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }
}

impl DeckWidget for MonitorState {
    fn id(&self) -> &'static str {
        "monitor"
    }

    fn height(&self, _config: &Config) -> u16 {
        3
    }

    fn sync_config(&mut self, config: &Config) {
        self.cfg_cpu = config.widget_bool("monitor_cpu", true);
        self.cfg_gpu = config.widget_bool("monitor_gpu", true);
        self.cfg_mem = config.widget_bool("monitor_mem", true);
        self.cfg_term = config.widget_bool("monitor_term", true);
        self.cfg_divider = config.widget_bool("monitor_divider", false);
        self.cfg_bar = config.widget_bool("monitor_bar", false);
        self.cfg_icons = config.widget_bool("monitor_icons", false);
        self.cfg_cpu_style.clear();
        self.cfg_cpu_style
            .push_str(config.widget_str("monitor_cpu_style", "pctgraph"));
        self.cfg_gpu_style.clear();
        self.cfg_gpu_style
            .push_str(config.widget_str("monitor_gpu_style", "pctgraph"));
        self.cfg_mem_style.clear();
        self.cfg_mem_style
            .push_str(config.widget_str("monitor_mem_style", "pctgraph"));
        self.cfg_bar_style.clear();
        self.cfg_bar_style
            .push_str(config.widget_str("monitor_bar_style", "background"));
        self.cfg_bar_width = config.widget_int("monitor_bar_width", 8).clamp(4, 16);
    }

    fn set_active(&mut self, active: bool) {
        self.is_active.store(active, Ordering::Relaxed);
        if active {
            self.ensure_started();
        }
    }

    fn tick(&mut self, ctx: &WidgetCtx) -> bool {
        let cur_cpu = self.cpu.load(Ordering::Relaxed);
        let cur_gpu = self.gpu.load(Ordering::Relaxed);
        let cur_mem = self.mem_used.load(Ordering::Relaxed);
        let cur_tick = self.tick_count.load(Ordering::Relaxed);

        if cur_tick != self.last_tick
            || cur_cpu != self.last_cpu
            || cur_gpu != self.last_gpu
            || cur_mem != self.last_mem
            || ctx.term_w != self.last_term_w
            || ctx.term_h != self.last_term_h
        {
            self.last_tick = cur_tick;
            self.last_cpu = cur_cpu;
            self.last_gpu = cur_gpu;
            self.last_mem = cur_mem;
            self.last_term_w = ctx.term_w;
            self.last_term_h = ctx.term_h;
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

        let cpu_key = theme.color_or("monitor_cpu_key", Gradient::Solid(Color::Blue));
        let cpu_val = theme.color_or("monitor_cpu_val", Gradient::Solid(Color::Magenta));
        let gpu_key = theme.color_or("monitor_gpu_key", Gradient::Solid(Color::Blue));
        let gpu_val = theme.color_or("monitor_gpu_val", Gradient::Solid(Color::Magenta));
        let mem_key = theme.color_or("monitor_mem_key", Gradient::Solid(Color::Blue));
        let mem_val = theme.color_or("monitor_mem_val", Gradient::Solid(Color::Magenta));
        let term_key = theme.color_or("monitor_term_key", Gradient::Solid(Color::Blue));
        let term_val = theme.color_or("monitor_term_val", Gradient::Solid(Color::Magenta));
        let divider_col = theme.color_or("monitor_divider", Gradient::Solid(Color::Gray));
        let bar_bounds = theme.color_or("monitor_bar_bounds", Gradient::Solid(Color::Gray));

        let cpu_icon = if self.cfg_icons { "◈ " } else { "CPU: " };
        let gpu_icon = if self.cfg_icons { "◆ " } else { "GPU: " };
        let mem_icon = if self.cfg_icons { "▣  " } else { "MEM: " };
        let term_icon = if self.cfg_icons { "■ " } else { "TERM: " };
        let bar_w = self.cfg_bar_width.clamp(4, 16);

        let effective_bar_style = if self.cfg_bar {
            self.cfg_bar_style.as_str()
        } else {
            "clean"
        };

        let mut final_cells: Vec<(char, Style)> = Vec::with_capacity(64);
        let push_sep = |cells: &mut Vec<(char, Style)>, show_div: bool| {
            if !cells.is_empty() {
                if show_div {
                    push_text(cells, "  |  ", &divider_col, &bg_none, Modifier::None);
                } else {
                    push_text(cells, "   ", &bg_none, &bg_none, Modifier::None);
                }
            }
        };

        if self.cfg_cpu {
            push_sep(&mut final_cells, self.cfg_divider);
            push_text(
                &mut final_cells,
                cpu_icon,
                &cpu_key,
                &bg_none,
                Modifier::Bold,
            );
            let cpu_style = self.cfg_cpu_style.as_str();
            if cpu_style == "pct" || cpu_style.starts_with("pct") {
                let spacing = if cpu_style.starts_with("pct") {
                    " "
                } else {
                    ""
                };
                push_text(
                    &mut final_cells,
                    &format!("{:>2}%{}", self.last_cpu, spacing),
                    &cpu_val,
                    &bg_none,
                    Modifier::None,
                );
            }
            if cpu_style == "bar" || cpu_style == "pctbar" {
                push_bar(
                    &mut final_cells,
                    self.last_cpu,
                    bar_w,
                    &cpu_val,
                    &bar_bounds,
                    effective_bar_style,
                );
            }
            if cpu_style == "graph" || cpu_style == "pctgraph" {
                let mut buf = [0u8; 32];
                let len = copy_hist(&self.cpu_hist, &mut buf);
                push_graph(
                    &mut final_cells,
                    &buf[..len],
                    bar_w,
                    &cpu_val,
                    &bar_bounds,
                    effective_bar_style,
                );
            }
        }

        if self.cfg_gpu {
            push_sep(&mut final_cells, self.cfg_divider);
            push_text(
                &mut final_cells,
                gpu_icon,
                &gpu_key,
                &bg_none,
                Modifier::Bold,
            );
            let gpu_style = self.cfg_gpu_style.as_str();
            if gpu_style == "pct" || gpu_style.starts_with("pct") {
                let spacing = if gpu_style.starts_with("pct") {
                    " "
                } else {
                    ""
                };
                push_text(
                    &mut final_cells,
                    &format!("{:>2}%{}", self.last_gpu, spacing),
                    &gpu_val,
                    &bg_none,
                    Modifier::None,
                );
            }
            if gpu_style == "bar" || gpu_style == "pctbar" {
                push_bar(
                    &mut final_cells,
                    self.last_gpu,
                    bar_w,
                    &gpu_val,
                    &bar_bounds,
                    effective_bar_style,
                );
            }
            if gpu_style == "graph" || gpu_style == "pctgraph" {
                let mut buf = [0u8; 32];
                let len = copy_hist(&self.gpu_hist, &mut buf);
                push_graph(
                    &mut final_cells,
                    &buf[..len],
                    bar_w,
                    &gpu_val,
                    &bar_bounds,
                    effective_bar_style,
                );
            }
        }

        if self.cfg_mem {
            push_sep(&mut final_cells, self.cfg_divider);
            push_text(
                &mut final_cells,
                mem_icon,
                &mem_key,
                &bg_none,
                Modifier::Bold,
            );

            let used = self.last_mem as f32 / 1024.0;
            let total = self.mem_total.load(Ordering::Relaxed) as f32 / 1024.0;
            let mem_pct = if total > 0.0 {
                ((used / total) * 100.0) as u8
            } else {
                0
            };

            let mem_style = self.cfg_mem_style.as_str();

            if mem_style == "used" {
                let s = if total > 0.0 {
                    format!("{:.1}/{:.1} GB", used, total)
                } else {
                    format!("{:.1} GB", used)
                };
                push_text(&mut final_cells, &s, &mem_val, &bg_none, Modifier::None);
            } else {
                if mem_style == "pct" || mem_style.starts_with("pct") {
                    let spacing = if mem_style.starts_with("pct") {
                        " "
                    } else {
                        ""
                    };
                    push_text(
                        &mut final_cells,
                        &format!("{:>2}%{}", mem_pct, spacing),
                        &mem_val,
                        &bg_none,
                        Modifier::None,
                    );
                }
                if mem_style == "bar" || mem_style == "pctbar" {
                    push_bar(
                        &mut final_cells,
                        mem_pct,
                        bar_w,
                        &mem_val,
                        &bar_bounds,
                        effective_bar_style,
                    );
                }
                if mem_style == "graph" || mem_style == "pctgraph" {
                    let mut buf = [0u8; 32];
                    let len = copy_hist(&self.mem_hist, &mut buf);
                    push_graph(
                        &mut final_cells,
                        &buf[..len],
                        bar_w,
                        &mem_val,
                        &bar_bounds,
                        effective_bar_style,
                    );
                }
            }
        }

        if self.cfg_term {
            push_sep(&mut final_cells, self.cfg_divider);
            push_text(
                &mut final_cells,
                term_icon,
                &term_key,
                &bg_none,
                Modifier::Bold,
            );
            push_text(
                &mut final_cells,
                &format!("{}x{}", ctx.term_w, ctx.term_h),
                &term_val,
                &bg_none,
                Modifier::None,
            );
        }

        let inner_w = b.width.saturating_sub(b.padding * 2);
        let inner_h = b.height.saturating_sub(b.padding * 2);

        let total_len = final_cells.len() as u16;
        let x = (inner_w.saturating_sub(total_len) / 2).max(0) + b.padding;
        let y = (inner_h.saturating_sub(1) / 2).max(0) + b.padding;

        for (i, (c, style)) in final_cells.into_iter().enumerate() {
            let cx = x + i as u16;
            if cx < b.width.saturating_sub(b.padding) {
                b.put_cell(crate::Cell::new(c, style), cx, y);
            }
        }
    }
}

fn copy_hist(hist: &Arc<Mutex<VecDeque<u8>>>, out: &mut [u8; 32]) -> usize {
    let guard = hist.lock().unwrap();
    let len = guard.len().min(32);
    let start = guard.len().saturating_sub(32);
    for (i, v) in guard.iter().skip(start).take(len).enumerate() {
        out[i] = *v;
    }
    len
}

#[cfg(target_os = "linux")]
fn get_linux_metrics(prev_idle: &mut u64, prev_non_idle: &mut u64) -> (u8, u32, u32) {
    let mut cpu_usage = 0;
    if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
        if let Some(line) = stat.lines().next() {
            let mut parts = line.split_whitespace();
            let _ = parts.next();
            let user: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let nice: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let system: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let idle: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let iowait: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let irq: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let softirq: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let steal: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);

            let idle_time = idle + iowait;
            let non_idle_time = user + nice + system + irq + softirq + steal;
            let total_time = idle_time + non_idle_time;

            let total_d = total_time.saturating_sub(*prev_idle + *prev_non_idle);
            let idle_d = idle_time.saturating_sub(*prev_idle);

            if total_d > 0 {
                cpu_usage = ((total_d - idle_d) * 100 / total_d) as u8;
            }

            *prev_idle = idle_time;
            *prev_non_idle = non_idle_time;
        }
    }

    let mut mem_total: u32 = 0;
    let mut mem_avail: u32 = 0;
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if line.starts_with("MemTotal:") {
                mem_total = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("0")
                    .parse::<u32>()
                    .unwrap_or(0)
                    / 1024;
            } else if line.starts_with("MemAvailable:") {
                mem_avail = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("0")
                    .parse::<u32>()
                    .unwrap_or(0)
                    / 1024;
            }
        }
    }
    let mem_used = mem_total.saturating_sub(mem_avail);

    (cpu_usage, mem_used, mem_total)
}

#[cfg(target_os = "windows")]
fn get_windows_metrics(
    prev_idle: &mut u64,
    prev_kernel: &mut u64,
    prev_user: &mut u64,
) -> (u8, u32, u32) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    let mut cpu_usage = 0;
    unsafe {
        let mut idle = std::mem::zeroed();
        let mut kernel = std::mem::zeroed();
        let mut user = std::mem::zeroed();
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
            let idle_time = (idle.dwHighDateTime as u64) << 32 | (idle.dwLowDateTime as u64);
            let kernel_time = (kernel.dwHighDateTime as u64) << 32 | (kernel.dwLowDateTime as u64);
            let user_time = (user.dwHighDateTime as u64) << 32 | (user.dwLowDateTime as u64);

            let sys_diff = (kernel_time + user_time).saturating_sub(*prev_kernel + *prev_user);
            let idle_diff = idle_time.saturating_sub(*prev_idle);

            if sys_diff > 0 {
                cpu_usage = ((sys_diff.saturating_sub(idle_diff)) * 100 / sys_diff) as u8;
            }

            *prev_idle = idle_time;
            *prev_kernel = kernel_time;
            *prev_user = user_time;
        }
    }

    let mut mem_used = 0;
    let mut mem_total = 0;
    unsafe {
        let mut mem_stat: MEMORYSTATUSEX = std::mem::zeroed();
        mem_stat.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem_stat) != 0 {
            mem_total = (mem_stat.ullTotalPhys / 1024 / 1024) as u32;
            let mem_avail = (mem_stat.ullAvailPhys / 1024 / 1024) as u32;
            mem_used = mem_total.saturating_sub(mem_avail);
        }
    }

    (cpu_usage, mem_used, mem_total)
}

#[cfg(target_os = "windows")]
fn start_gpu_monitor(
    c_active: Arc<AtomicBool>,
    c_running: Arc<AtomicBool>,
) -> std::sync::mpsc::Receiver<u8> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::io::BufRead;
        use std::os::windows::process::CommandExt;

        let mut has_nvidia: Option<bool> = None;

        while c_running.load(Ordering::Relaxed) {
            if !c_active.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(200));
                continue;
            }

            let nvidia = match has_nvidia {
                Some(v) => v,
                None => {
                    let ok = std::process::Command::new("nvidia-smi")
                        .arg("--help")
                        .creation_flags(0x08000000)
                        .output()
                        .is_ok();
                    has_nvidia = Some(ok);
                    ok
                }
            };

            if nvidia {
                while c_running.load(Ordering::Relaxed) && c_active.load(Ordering::Relaxed) {
                    if let Ok(out) = std::process::Command::new("nvidia-smi")
                        .args(&[
                            "--query-gpu=utilization.gpu",
                            "--format=csv,noheader,nounits",
                        ])
                        .creation_flags(0x08000000)
                        .output()
                    {
                        if let Ok(s) = String::from_utf8(out.stdout) {
                            let mut max_usage: u8 = 0;
                            let mut found = false;
                            for line in s.lines() {
                                if let Ok(usage) = line.trim().parse::<u8>() {
                                    max_usage = max_usage.max(usage);
                                    found = true;
                                }
                            }
                            if found && tx.send(max_usage).is_err() {
                                return;
                            }
                        }
                    }
                    for _ in 0..5 {
                        if !c_running.load(Ordering::Relaxed) || !c_active.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(200));
                    }
                }
                continue;
            }

            let mut cmd = std::process::Command::new("powershell");
            let pid = std::process::id();
            let script = format!(
                "while(Get-Process -Id {} -ErrorAction SilentlyContinue) {{ $val = (Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction SilentlyContinue | Measure-Object -Property UtilizationPercentage -Sum).Sum; if ($null -eq $val) {{ echo 0 }} else {{ echo $val }}; Start-Sleep -Seconds 1 }}",
                pid
            );
            cmd.args(&["-NoProfile", "-Command", &script]);
            cmd.creation_flags(0x08000000);
            cmd.stdout(std::process::Stdio::piped());

            if let Ok(mut child) = cmd.spawn() {
                if let Some(stdout) = child.stdout.take() {
                    let reader = std::io::BufReader::new(stdout);
                    for line in reader.lines().filter_map(Result::ok) {
                        if !c_running.load(Ordering::Relaxed) || !c_active.load(Ordering::Relaxed) {
                            break;
                        }
                        if let Ok(usage) = line.trim().parse::<f64>() {
                            let u = (usage.round() as u32).min(100) as u8;
                            if tx.send(u).is_err() {
                                let _ = child.kill();
                                let _ = child.wait();
                                return;
                            }
                        }
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
            } else {
                thread::sleep(Duration::from_secs(1));
            }
        }
    });
    rx
}

#[cfg(target_os = "linux")]
fn start_gpu_monitor(
    c_active: Arc<AtomicBool>,
    c_running: Arc<AtomicBool>,
) -> std::sync::mpsc::Receiver<u8> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut has_nvidia: Option<bool> = None;
        let mut prev_busy: std::collections::HashMap<std::path::PathBuf, u64> =
            std::collections::HashMap::new();
        let mut prev_time: std::collections::HashMap<std::path::PathBuf, std::time::Instant> =
            std::collections::HashMap::new();

        while c_running.load(Ordering::Relaxed) {
            if !c_active.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(200));
                continue;
            }

            let nvidia = match has_nvidia {
                Some(v) => v,
                None => {
                    let ok = std::process::Command::new("nvidia-smi")
                        .arg("--help")
                        .output()
                        .is_ok();
                    has_nvidia = Some(ok);
                    ok
                }
            };

            if nvidia {
                if let Ok(out) = std::process::Command::new("nvidia-smi")
                    .args(&[
                        "--query-gpu=utilization.gpu",
                        "--format=csv,noheader,nounits",
                    ])
                    .output()
                {
                    if let Ok(s) = String::from_utf8(out.stdout) {
                        let mut max_usage: u8 = 0;
                        let mut found = false;
                        for line in s.lines() {
                            if let Ok(usage) = line.trim().parse::<u8>() {
                                max_usage = max_usage.max(usage);
                                found = true;
                            }
                        }
                        if found && tx.send(max_usage).is_err() {
                            return;
                        }
                    }
                }
            } else {
                let mut max_usage: u8 = 0;
                if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
                    for entry in entries.filter_map(Result::ok) {
                        let path = entry.path();
                        if let Some(name) = path.file_name() {
                            let name_str = name.to_string_lossy();
                            if name_str.starts_with("card") && !name_str.contains('-') {
                                let busy_percent_path = path.join("device/gpu_busy_percent");
                                if let Ok(s) = std::fs::read_to_string(&busy_percent_path) {
                                    if let Ok(usage) = s.trim().parse::<u8>() {
                                        max_usage = max_usage.max(usage);
                                        continue;
                                    }
                                }

                                let paths_to_check = [
                                    path.join("engine/rcs0/busy_time"),
                                    path.join("gt/gt0/engine/rcs0/busy_time"),
                                ];
                                let mut found_busy = false;
                                for busy_path in paths_to_check {
                                    if let Ok(s) = std::fs::read_to_string(&busy_path) {
                                        if let Ok(busy_ns) = s.trim().parse::<u64>() {
                                            let now = std::time::Instant::now();
                                            if let (Some(&p_busy), Some(&p_time)) = (
                                                prev_busy.get(&busy_path),
                                                prev_time.get(&busy_path),
                                            ) {
                                                let elapsed_ns =
                                                    now.duration_since(p_time).as_nanos() as u64;
                                                if elapsed_ns > 0 {
                                                    let busy_diff = busy_ns.saturating_sub(p_busy);
                                                    let usage = (busy_diff * 100) / elapsed_ns;
                                                    max_usage =
                                                        max_usage.max(usage.clamp(0, 100) as u8);
                                                }
                                            }
                                            prev_busy.insert(busy_path.clone(), busy_ns);
                                            prev_time.insert(busy_path, now);
                                            found_busy = true;
                                            break;
                                        }
                                    }
                                }

                                if found_busy {
                                    continue;
                                }

                                let act_path = path.join("gt_act_freq_mhz");
                                let max_path = path.join("gt_max_freq_mhz");
                                let min_path = path.join("gt_min_freq_mhz");

                                if let (Ok(act_str), Ok(max_str)) = (
                                    std::fs::read_to_string(&act_path),
                                    std::fs::read_to_string(&max_path),
                                ) {
                                    let act = act_str.trim().parse::<u64>().unwrap_or(0);
                                    let max = max_str.trim().parse::<u64>().unwrap_or(1);
                                    let min = std::fs::read_to_string(&min_path)
                                        .unwrap_or_default()
                                        .trim()
                                        .parse::<u64>()
                                        .unwrap_or(0);

                                    if max > min {
                                        let clamped_act = act.max(min).min(max);
                                        let usage = ((clamped_act - min) * 100) / (max - min);
                                        max_usage = max_usage.max(usage as u8);
                                    } else if max > 0 {
                                        let usage = (act * 100) / max;
                                        max_usage = max_usage.max(usage.clamp(0, 100) as u8);
                                    }
                                }
                            }
                        }
                    }
                }
                if tx.send(max_usage).is_err() {
                    break;
                }
            }

            for _ in 0..5 {
                if !c_running.load(Ordering::Relaxed) || !c_active.load(Ordering::Relaxed) {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
        }
    });
    rx
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn start_gpu_monitor(
    c_active: Arc<AtomicBool>,
    c_running: Arc<AtomicBool>,
) -> std::sync::mpsc::Receiver<u8> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while c_running.load(Ordering::Relaxed) {
            if !c_active.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(200));
                continue;
            }
            if tx.send(0).is_err() {
                break;
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
    rx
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

fn push_bar(
    cells: &mut Vec<(char, Style)>,
    usage: u8,
    width: usize,
    fg: &Gradient,
    bounds: &Gradient,
    mode: &str,
) {
    let chars = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];
    let frac = (usage as u32 * (width as u32 * 8)) / 100;
    let full = (frac / 8) as usize;
    let rem = (frac % 8) as usize;

    if mode == "caps" {
        cells.push((
            '[',
            Style {
                fg: bounds.color_at(0, 1),
                bg: Color::None,
                md: Modifier::Bold,
            },
        ));
    }

    for i in 0..width {
        let c = if i < full {
            chars[8]
        } else if i == full {
            chars[rem]
        } else {
            ' '
        };

        let bg_color = if mode == "background" {
            bounds.color_at(i, width)
        } else {
            Color::None
        };

        cells.push((
            c,
            Style {
                fg: fg.color_at(i, width),
                bg: bg_color,
                md: Modifier::None,
            },
        ));
    }

    if mode == "caps" {
        cells.push((
            ']',
            Style {
                fg: bounds.color_at(0, 1),
                bg: Color::None,
                md: Modifier::Bold,
            },
        ));
    }
}

fn braille_char(v1: u8, v2: u8) -> char {
    let h1 = match v1 {
        0 => 0,
        1..=24 => 1,
        25..=49 => 2,
        50..=74 => 3,
        _ => 4,
    };
    let h2 = match v2 {
        0 => 0,
        1..=24 => 1,
        25..=49 => 2,
        50..=74 => 3,
        _ => 4,
    };
    let left = match h1 {
        1 => 0x40,
        2 => 0x44,
        3 => 0x46,
        4 => 0x47,
        _ => 0,
    };
    let right = match h2 {
        1 => 0x80,
        2 => 0xA0,
        3 => 0xB0,
        4 => 0xB8,
        _ => 0,
    };
    std::char::from_u32(0x2800 + left + right).unwrap_or(' ')
}

fn push_graph(
    cells: &mut Vec<(char, Style)>,
    hist: &[u8],
    width: usize,
    fg: &Gradient,
    bounds: &Gradient,
    mode: &str,
) {
    let req_hist = width * 2;
    let mut padded = [0u8; 32];
    let used_len = req_hist.min(32);

    let take_count = hist.len().min(used_len);
    let offset = hist.len() - take_count;
    let pad_offset = used_len - take_count;

    for i in 0..take_count {
        padded[pad_offset + i] = hist[offset + i];
    }

    if mode == "caps" {
        cells.push((
            '[',
            Style {
                fg: bounds.color_at(0, 1),
                bg: Color::None,
                md: Modifier::Bold,
            },
        ));
    }

    for i in 0..width {
        let idx = i * 2;
        let v1 = if idx < used_len { padded[idx] } else { 0 };
        let v2 = if idx + 1 < used_len {
            padded[idx + 1]
        } else {
            0
        };
        let c = braille_char(v1, v2);

        let bg_color = if mode == "background" {
            bounds.color_at(i, width)
        } else {
            Color::None
        };

        cells.push((
            c,
            Style {
                fg: fg.color_at(i, width),
                bg: bg_color,
                md: Modifier::None,
            },
        ));
    }

    if mode == "caps" {
        cells.push((
            ']',
            Style {
                fg: bounds.color_at(0, 1),
                bg: Color::None,
                md: Modifier::Bold,
            },
        ));
    }
}
