use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::panels::widgets::{WidgetValue, find_descriptor, find_setting_def, registry};

const DEFAULT_CONFIG: &str = include_str!("template.conf");
static NEXT_CONFIG_VERSION: AtomicU64 = AtomicU64::new(1);

fn next_version() -> u64 {
    NEXT_CONFIG_VERSION.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone)]
pub struct Config {
    pub settings_style: String,
    pub setting_indicator_choice: String,
    pub setting_indicator_int: String,
    pub setting_indicator_float: String,
    pub fancy_bools: bool,
    pub indicator_style: String,
    pub border_style: String,
    pub theme: String,
    pub lib_sorting: String,
    pub tabs_num: usize,
    pub lib_width: usize,
    pub deck: bool,
    pub deck_mode: String,
    pub show_caret: bool,
    pub highlight_trailing_spaces: bool,

    pub scrollbar_vertical: bool,
    pub scrollbar_vertical_mode: String,
    pub scrollbar_vertical_style: String,
    pub scrollbar_horizontal: bool,
    pub scrollbar_horizontal_mode: String,
    pub scrollbar_horizontal_style: String,

    pub double_q_exit: bool,

    pub edit_tab_backspace: bool,
    pub edit_auto_indent: bool,
    pub edit_auto_bracket: bool,
    pub edit_error_highlight: String,
    pub bind_edit_insert: char,
    pub bind_edit_visual: char,
    pub bind_edit_fold: char,
    pub bind_edit_left: char,
    pub bind_edit_right: char,
    pub bind_edit_up: char,
    pub bind_edit_down: char,
    pub bind_edit_word_next: char,
    pub bind_edit_word_prev: char,
    pub bind_edit_line_start: char,
    pub bind_edit_line_end: char,
    pub bind_edit_select_all: char,
    pub bind_edit_file_bounds: char,
    pub bind_edit_delete: char,
    pub bind_edit_copy: char,
    pub bind_edit_paste: char,
    pub bind_edit_search: char,
    pub bind_edit_error_jump: char,
    pub bind_edit_undo: char,
    pub bind_edit_redo: char,
    pub bind_edit_save: char,

    pub bind_lib_new_file: char,
    pub bind_lib_new_folder: char,
    pub bind_lib_edit: char,
    pub bind_lib_rename: char,
    pub bind_lib_delete: char,
    pub bind_lib_move_up: char,
    pub bind_lib_move_down: char,
    pub bind_lib_move_out: char,
    pub bind_lib_move_in: char,

    pub widget_settings: HashMap<String, WidgetValue>,
    pub version: u64,
}

impl Default for Config {
    fn default() -> Self {
        let mut config = Self {
            settings_style: String::new(),
            setting_indicator_choice: String::new(),
            setting_indicator_int: String::new(),
            setting_indicator_float: String::new(),
            fancy_bools: false,
            indicator_style: String::new(),
            border_style: String::new(),
            theme: String::new(),
            lib_sorting: String::new(),
            tabs_num: 0,
            lib_width: 0,
            deck: false,
            deck_mode: String::new(),
            show_caret: false,
            highlight_trailing_spaces: false,

            scrollbar_vertical: false,
            scrollbar_vertical_mode: String::new(),
            scrollbar_vertical_style: String::new(),
            scrollbar_horizontal: false,
            scrollbar_horizontal_mode: String::new(),
            scrollbar_horizontal_style: String::new(),

            double_q_exit: false,

            edit_tab_backspace: false,
            edit_auto_indent: false,
            edit_auto_bracket: false,
            edit_error_highlight: String::new(),
            bind_edit_insert: '\0',
            bind_edit_visual: '\0',
            bind_edit_fold: '\0',
            bind_edit_left: '\0',
            bind_edit_right: '\0',
            bind_edit_up: '\0',
            bind_edit_down: '\0',
            bind_edit_word_next: '\0',
            bind_edit_word_prev: '\0',
            bind_edit_line_start: '\0',
            bind_edit_line_end: '\0',
            bind_edit_select_all: '\0',
            bind_edit_file_bounds: '\0',
            bind_edit_delete: '\0',
            bind_edit_copy: '\0',
            bind_edit_paste: '\0',
            bind_edit_search: '\0',
            bind_edit_error_jump: '\0',
            bind_edit_undo: '\0',
            bind_edit_redo: '\0',
            bind_edit_save: '\0',

            bind_lib_new_file: '\0',
            bind_lib_new_folder: '\0',
            bind_lib_edit: '\0',
            bind_lib_rename: '\0',
            bind_lib_delete: '\0',
            bind_lib_move_up: '\0',
            bind_lib_move_down: '\0',
            bind_lib_move_out: '\0',
            bind_lib_move_in: '\0',

            widget_settings: HashMap::new(),
            version: next_version(),
        };
        config.init_widget_defaults();
        config.parse_str(DEFAULT_CONFIG).unwrap();
        config
    }
}

impl Config {
    pub fn get_border(&self) -> crate::Border {
        match self.border_style.as_str() {
            "round" => crate::Border::Rounded,
            "heavy" => crate::Border::Heavy,
            _ => crate::Border::Light,
        }
    }

    pub fn bump_version(&mut self) {
        self.version = next_version();
    }

    fn init_widget_defaults(&mut self) {
        for desc in registry() {
            for def in desc.settings {
                self.widget_settings
                    .insert(def.key.to_string(), def.kind.default_value());
            }
        }
    }

    pub fn widget_bool(&self, key: &str, default: bool) -> bool {
        match self.widget_settings.get(key) {
            Some(WidgetValue::Bool(b)) => *b,
            _ => default,
        }
    }

    pub fn widget_int(&self, key: &str, default: usize) -> usize {
        match self.widget_settings.get(key) {
            Some(WidgetValue::Int(v)) => *v,
            _ => default,
        }
    }

    pub fn widget_float(&self, key: &str, default: f32) -> f32 {
        match self.widget_settings.get(key) {
            Some(WidgetValue::Float(v)) => *v,
            _ => default,
        }
    }

    pub fn widget_str<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        match self.widget_settings.get(key) {
            Some(WidgetValue::String(s)) => s.as_str(),
            _ => default,
        }
    }

    pub fn set_widget_value(&mut self, key: &str, val: WidgetValue) {
        self.widget_settings.insert(key.to_string(), val);
        self.version = next_version();
    }

    pub fn reset_widget(&mut self, widget_id: &str) {
        if let Some(desc) = find_descriptor(widget_id) {
            for def in desc.settings {
                self.widget_settings
                    .insert(def.key.to_string(), def.kind.default_value());
            }
            self.version = next_version();
        }
    }

    fn parse_str(&mut self, contents: &str) -> Result<(), String> {
        for line in contents.lines() {
            let trimmed = line.trim();

            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }

            if let Some((key, val)) = trimmed.split_once('=') {
                let key = key.trim();
                let mut val = val.trim();

                val = val.split_once(" #").map_or(val, |(v, _)| v).trim();

                match key {
                    "settings_style" => self.settings_style = val.to_string(),
                    "setting_indicator_choice" => self.setting_indicator_choice = val.to_string(),
                    "setting_indicator_int" => self.setting_indicator_int = val.to_string(),
                    "setting_indicator_float" => self.setting_indicator_float = val.to_string(),
                    "fancy_bools" => self.fancy_bools = val.parse().unwrap_or(self.fancy_bools),
                    "indicator_style" => self.indicator_style = val.to_string(),
                    "border_style" => self.border_style = val.to_string(),
                    "theme" => self.theme = val.to_string(),
                    "lib_sorting" => self.lib_sorting = val.to_string(),
                    "tabs_num" => self.tabs_num = val.parse().unwrap_or(self.tabs_num).clamp(1, 6),
                    "lib_width" => {
                        self.lib_width = val.parse().unwrap_or(self.lib_width).clamp(16, 64)
                    }
                    "deck" => self.deck = val.parse().unwrap_or(self.deck),
                    "deck_mode" => self.deck_mode = val.to_string(),
                    "show_caret" => self.show_caret = val.parse().unwrap_or(self.show_caret),
                    "highlight_trailing_spaces" => {
                        self.highlight_trailing_spaces =
                            val.parse().unwrap_or(self.highlight_trailing_spaces)
                    }

                    "scrollbar_vertical" => {
                        self.scrollbar_vertical = val.parse().unwrap_or(self.scrollbar_vertical)
                    }
                    "scrollbar_vertical_mode" => self.scrollbar_vertical_mode = val.to_string(),
                    "scrollbar_vertical_style" => self.scrollbar_vertical_style = val.to_string(),
                    "scrollbar_horizontal" => {
                        self.scrollbar_horizontal = val.parse().unwrap_or(self.scrollbar_horizontal)
                    }
                    "scrollbar_horizontal_mode" => self.scrollbar_horizontal_mode = val.to_string(),
                    "scrollbar_horizontal_style" => {
                        self.scrollbar_horizontal_style = val.to_string()
                    }

                    "double_q_exit" => {
                        self.double_q_exit = val.parse().unwrap_or(self.double_q_exit)
                    }

                    "edit_tab_backspace" => {
                        self.edit_tab_backspace = val.parse().unwrap_or(self.edit_tab_backspace)
                    }
                    "edit_auto_indent" => {
                        self.edit_auto_indent = val.parse().unwrap_or(self.edit_auto_indent)
                    }
                    "edit_auto_bracket" => {
                        self.edit_auto_bracket = val.parse().unwrap_or(self.edit_auto_bracket)
                    }
                    "edit_error_highlight" => self.edit_error_highlight = val.to_string(),
                    "bind_edit_insert" => {
                        self.bind_edit_insert = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_insert)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_visual" => {
                        self.bind_edit_visual = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_visual)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_fold" => {
                        self.bind_edit_fold = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_fold)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_left" => {
                        self.bind_edit_left = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_left)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_right" => {
                        self.bind_edit_right = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_right)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_up" => {
                        self.bind_edit_up = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_up)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_down" => {
                        self.bind_edit_down = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_down)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_word_next" => {
                        self.bind_edit_word_next = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_word_next)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_word_prev" => {
                        self.bind_edit_word_prev = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_word_prev)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_line_start" => {
                        self.bind_edit_line_start = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_line_start)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_line_end" => {
                        self.bind_edit_line_end = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_line_end)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_select_all" => {
                        self.bind_edit_select_all = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_select_all)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_file_bounds" => {
                        self.bind_edit_file_bounds = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_file_bounds)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_delete" => {
                        self.bind_edit_delete = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_delete)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_copy" => {
                        self.bind_edit_copy = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_copy)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_paste" => {
                        self.bind_edit_paste = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_paste)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_search" => {
                        self.bind_edit_search = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_search)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_error_jump" => {
                        self.bind_edit_error_jump = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_error_jump)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_undo" => {
                        self.bind_edit_undo = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_undo)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_redo" => {
                        self.bind_edit_redo = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_redo)
                            .to_ascii_lowercase()
                    }
                    "bind_edit_save" => {
                        self.bind_edit_save = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_edit_save)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_new_file" => {
                        self.bind_lib_new_file = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_new_file)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_new_folder" => {
                        self.bind_lib_new_folder = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_new_folder)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_edit" => {
                        self.bind_lib_edit = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_edit)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_rename" => {
                        self.bind_lib_rename = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_rename)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_delete" => {
                        self.bind_lib_delete = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_delete)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_move_up" => {
                        self.bind_lib_move_up = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_move_up)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_move_down" => {
                        self.bind_lib_move_down = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_move_down)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_move_out" => {
                        self.bind_lib_move_out = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_move_out)
                            .to_ascii_lowercase()
                    }
                    "bind_lib_move_in" => {
                        self.bind_lib_move_in = val
                            .chars()
                            .next()
                            .unwrap_or(self.bind_lib_move_in)
                            .to_ascii_lowercase()
                    }
                    _ => {
                        if let Some(def) = find_setting_def(key) {
                            if let Some(wv) = def.kind.parse(val) {
                                self.widget_settings.insert(key.to_string(), wv);
                            }
                        }
                    }
                }
            }
        }
        self.version = next_version();
        Ok(())
    }

    pub fn reset_appearance(&mut self) {
        let default = Config::default();
        self.indicator_style = default.indicator_style;
        self.border_style = default.border_style;
        self.theme = default.theme;
        self.tabs_num = default.tabs_num;
        self.lib_width = default.lib_width;
        self.show_caret = default.show_caret;
        self.highlight_trailing_spaces = default.highlight_trailing_spaces;
        self.scrollbar_vertical = default.scrollbar_vertical;
        self.scrollbar_vertical_mode = default.scrollbar_vertical_mode;
        self.scrollbar_vertical_style = default.scrollbar_vertical_style;
        self.scrollbar_horizontal = default.scrollbar_horizontal;
        self.scrollbar_horizontal_mode = default.scrollbar_horizontal_mode;
        self.scrollbar_horizontal_style = default.scrollbar_horizontal_style;
        self.version = next_version();
    }

    pub fn reset_settings_menu(&mut self) {
        let default = Config::default();
        self.settings_style = default.settings_style;
        self.setting_indicator_choice = default.setting_indicator_choice;
        self.setting_indicator_int = default.setting_indicator_int;
        self.setting_indicator_float = default.setting_indicator_float;
        self.fancy_bools = default.fancy_bools;
        self.version = next_version();
    }

    pub fn reset_deck(&mut self) {
        let default = Config::default();
        self.deck = default.deck;
        self.deck_mode = default.deck_mode;
        self.version = next_version();
    }

    pub fn reset_library(&mut self) {
        let default = Config::default();
        self.lib_width = default.lib_width;
        self.lib_sorting = default.lib_sorting;
        self.version = next_version();
    }

    pub fn reset_editor(&mut self) {
        let default = Config::default();
        self.edit_tab_backspace = default.edit_tab_backspace;
        self.edit_auto_indent = default.edit_auto_indent;
        self.edit_auto_bracket = default.edit_auto_bracket;
        self.edit_error_highlight = default.edit_error_highlight;
        self.version = next_version();
    }

    pub fn reset_edit_keybinds(&mut self) {
        let default = Config::default();
        self.bind_edit_insert = default.bind_edit_insert;
        self.bind_edit_visual = default.bind_edit_visual;
        self.bind_edit_fold = default.bind_edit_fold;
        self.bind_edit_left = default.bind_edit_left;
        self.bind_edit_right = default.bind_edit_right;
        self.bind_edit_up = default.bind_edit_up;
        self.bind_edit_down = default.bind_edit_down;
        self.bind_edit_word_next = default.bind_edit_word_next;
        self.bind_edit_word_prev = default.bind_edit_word_prev;
        self.bind_edit_line_start = default.bind_edit_line_start;
        self.bind_edit_line_end = default.bind_edit_line_end;
        self.bind_edit_select_all = default.bind_edit_select_all;
        self.bind_edit_file_bounds = default.bind_edit_file_bounds;
        self.bind_edit_delete = default.bind_edit_delete;
        self.bind_edit_copy = default.bind_edit_copy;
        self.bind_edit_paste = default.bind_edit_paste;
        self.bind_edit_search = default.bind_edit_search;
        self.bind_edit_error_jump = default.bind_edit_error_jump;
        self.bind_edit_undo = default.bind_edit_undo;
        self.bind_edit_redo = default.bind_edit_redo;
        self.bind_edit_save = default.bind_edit_save;
        self.version = next_version();
    }

    pub fn reset_lib_keybinds(&mut self) {
        let default = Config::default();
        self.bind_lib_new_file = default.bind_lib_new_file;
        self.bind_lib_new_folder = default.bind_lib_new_folder;
        self.bind_lib_edit = default.bind_lib_edit;
        self.bind_lib_rename = default.bind_lib_rename;
        self.bind_lib_delete = default.bind_lib_delete;
        self.bind_lib_move_up = default.bind_lib_move_up;
        self.bind_lib_move_down = default.bind_lib_move_down;
        self.bind_lib_move_out = default.bind_lib_move_out;
        self.bind_lib_move_in = default.bind_lib_move_in;
        self.version = next_version();
    }

    pub fn serialize(&self) -> String {
        let mut output = String::with_capacity(DEFAULT_CONFIG.len() + 2048);

        for line in DEFAULT_CONFIG.lines() {
            let trimmed = line.trim();

            if trimmed.is_empty() || trimmed.starts_with('#') {
                output.push_str(line);
                output.push('\n');
                continue;
            }

            if let Some((key, comment_part)) = line.split_once('=') {
                let key_str = key.trim();

                let comment = if let Some((_, c)) = comment_part.split_once(" #") {
                    format!(" #{}", c)
                } else {
                    String::new()
                };

                match key_str {
                    "settings_style" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.settings_style, comment
                    )
                    .unwrap(),
                    "setting_indicator_choice" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.setting_indicator_choice, comment
                    )
                    .unwrap(),
                    "setting_indicator_int" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.setting_indicator_int, comment
                    )
                    .unwrap(),
                    "setting_indicator_float" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.setting_indicator_float, comment
                    )
                    .unwrap(),
                    "fancy_bools" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.fancy_bools, comment)
                            .unwrap()
                    }
                    "indicator_style" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.indicator_style, comment
                    )
                    .unwrap(),
                    "border_style" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.border_style, comment
                    )
                    .unwrap(),
                    "theme" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.theme, comment).unwrap()
                    }
                    "lib_sorting" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.lib_sorting, comment)
                            .unwrap()
                    }
                    "tabs_num" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.tabs_num, comment).unwrap()
                    }
                    "lib_width" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.lib_width, comment)
                            .unwrap()
                    }
                    "deck" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.deck, comment).unwrap()
                    }
                    "deck_mode" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.deck_mode, comment)
                            .unwrap();
                        for desc in registry() {
                            if !desc.settings.is_empty() {
                                output.push('\n');
                                for def in desc.settings {
                                    if let Some(val) = self.widget_settings.get(def.key) {
                                        writeln!(&mut output, "{} = {}", def.key, val).unwrap();
                                    } else {
                                        writeln!(
                                            &mut output,
                                            "{} = {}",
                                            def.key,
                                            def.kind.default_value()
                                        )
                                        .unwrap();
                                    }
                                }
                            }
                        }
                    }
                    "show_caret" => {
                        writeln!(&mut output, "{} = {}{}", key_str, self.show_caret, comment)
                            .unwrap()
                    }
                    "highlight_trailing_spaces" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.highlight_trailing_spaces, comment
                    )
                    .unwrap(),

                    "scrollbar_vertical" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.scrollbar_vertical, comment
                    )
                    .unwrap(),
                    "scrollbar_vertical_mode" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.scrollbar_vertical_mode, comment
                    )
                    .unwrap(),
                    "scrollbar_vertical_style" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.scrollbar_vertical_style, comment
                    )
                    .unwrap(),
                    "scrollbar_horizontal" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.scrollbar_horizontal, comment
                    )
                    .unwrap(),
                    "scrollbar_horizontal_mode" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.scrollbar_horizontal_mode, comment
                    )
                    .unwrap(),
                    "scrollbar_horizontal_style" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.scrollbar_horizontal_style, comment
                    )
                    .unwrap(),

                    "double_q_exit" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.double_q_exit, comment
                    )
                    .unwrap(),

                    "edit_tab_backspace" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.edit_tab_backspace, comment
                    )
                    .unwrap(),
                    "edit_auto_indent" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.edit_auto_indent, comment
                    )
                    .unwrap(),
                    "edit_auto_bracket" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.edit_auto_bracket, comment
                    )
                    .unwrap(),
                    "edit_error_highlight" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.edit_error_highlight, comment
                    )
                    .unwrap(),
                    "bind_edit_insert" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_insert, comment
                    )
                    .unwrap(),
                    "bind_edit_visual" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_visual, comment
                    )
                    .unwrap(),
                    "bind_edit_fold" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_fold, comment
                    )
                    .unwrap(),
                    "bind_edit_left" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_left, comment
                    )
                    .unwrap(),
                    "bind_edit_right" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_right, comment
                    )
                    .unwrap(),
                    "bind_edit_up" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_up, comment
                    )
                    .unwrap(),
                    "bind_edit_down" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_down, comment
                    )
                    .unwrap(),
                    "bind_edit_word_next" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_word_next, comment
                    )
                    .unwrap(),
                    "bind_edit_word_prev" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_word_prev, comment
                    )
                    .unwrap(),
                    "bind_edit_line_start" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_line_start, comment
                    )
                    .unwrap(),
                    "bind_edit_line_end" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_line_end, comment
                    )
                    .unwrap(),
                    "bind_edit_select_all" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_select_all, comment
                    )
                    .unwrap(),
                    "bind_edit_file_bounds" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_file_bounds, comment
                    )
                    .unwrap(),
                    "bind_edit_delete" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_delete, comment
                    )
                    .unwrap(),
                    "bind_edit_copy" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_copy, comment
                    )
                    .unwrap(),
                    "bind_edit_paste" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_paste, comment
                    )
                    .unwrap(),
                    "bind_edit_search" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_search, comment
                    )
                    .unwrap(),
                    "bind_edit_error_jump" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_error_jump, comment
                    )
                    .unwrap(),
                    "bind_edit_undo" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_undo, comment
                    )
                    .unwrap(),
                    "bind_edit_redo" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_redo, comment
                    )
                    .unwrap(),
                    "bind_edit_save" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_edit_save, comment
                    )
                    .unwrap(),

                    "bind_lib_new_file" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_new_file, comment
                    )
                    .unwrap(),
                    "bind_lib_new_folder" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_new_folder, comment
                    )
                    .unwrap(),
                    "bind_lib_edit" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_edit, comment
                    )
                    .unwrap(),
                    "bind_lib_rename" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_rename, comment
                    )
                    .unwrap(),
                    "bind_lib_delete" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_delete, comment
                    )
                    .unwrap(),
                    "bind_lib_move_up" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_move_up, comment
                    )
                    .unwrap(),
                    "bind_lib_move_down" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_move_down, comment
                    )
                    .unwrap(),
                    "bind_lib_move_out" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_move_out, comment
                    )
                    .unwrap(),
                    "bind_lib_move_in" => writeln!(
                        &mut output,
                        "{} = {}{}",
                        key_str, self.bind_lib_move_in, comment
                    )
                    .unwrap(),
                    _ => {
                        output.push_str(line);
                        output.push('\n');
                    }
                }
            } else {
                output.push_str(line);
                output.push('\n');
            }
        }

        output
    }

    pub fn save(&self) {
        let config_dir_base =
            crate::get_config_dir().expect("Failed to locate the system configuration directory.");

        let config_dir = config_dir_base.join("conf");
        let config_file = config_dir.join("config.conf");

        let output = self.serialize();

        if !config_dir.exists() {
            let _ = fs::create_dir_all(&config_dir);
        }

        let _ = fs::write(config_file, output);
    }
}

pub fn init() -> Result<Config, String> {
    let config_dir_base = crate::get_config_dir()?;
    let config_dir = config_dir_base.join("conf");
    let config_file = config_dir.join("config.conf");

    if !config_dir.exists() {
        fs::create_dir_all(&config_dir)
            .map_err(|e| format!("Failed to create config directory: {}", e))?;
    }

    if !config_file.exists() {
        fs::write(&config_file, Config::default().serialize())
            .map_err(|e| format!("Failed to write default config file: {}", e))?;
    }

    let contents = fs::read_to_string(&config_file)
        .map_err(|e| format!("Failed to read config file: {}", e))?;

    let mut config = Config::default();
    if let Err(e) = config.parse_str(&contents) {
        return Err(format!("Config file is corrupted: {}", e));
    }

    Ok(config)
}

pub fn reset_to_default() -> Result<(), String> {
    let config_dir_base = crate::get_config_dir()?;
    let config_dir = config_dir_base.join("conf");
    let config_file = config_dir.join("config.conf");

    if !config_dir.exists() {
        fs::create_dir_all(&config_dir)
            .map_err(|e| format!("Failed to create config directory: {}", e))?;
    }

    fs::write(&config_file, Config::default().serialize())
        .map_err(|e| format!("Failed to write default config file: {}", e))?;

    Ok(())
}
