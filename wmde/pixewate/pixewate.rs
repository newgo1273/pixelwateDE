// SPDX-License-Identifier: MIT

use std::collections::VecDeque;
use std::ffi::{c_char, c_int, CString};
use std::fs;
use std::io::Read;
use std::os::raw::c_long;
use std::path::{Path, PathBuf};
use std::process::Command;

mod model;

const HEADER_H: i32 = 40;
const TASKBAR_H: i32 = 36;
const TITLEBAR_H: i32 = 26;
const MENU_ROW_H: i32 = 23;
const MAX_WINDOWS: usize = 12;

const SURFACE: u32 = 0x202026;
const DARK: u32 = 0x050506;
const MUTED: u32 = 0x45454D;
const WHITE: u32 = 0xFFFFFF;
const LOGO_WIDTH: usize = 320;
const LOGO_HEIGHT: usize = 75;
const PIXELWATE_LOGO: &[u8] = include_bytes!("pixelwate-logo.rgba");

#[repr(C)]
struct Theme {
    bg: u32,
    surface: u32,
    accent: u32,
    accent_alt: u32,
    text: u32,
    border: u32,
}

#[repr(C)]
struct Appearance {
    bg: u32,
    accent: u32,
    accent_alt: u32,
    cursor_scale: c_int,
}

#[repr(C)]
struct Framebuffer {
    fb_fd: c_int,
    width: u32,
    height: u32,
    stride: u32,
    bpp: u32,
    red_offset: u32,
    red_length: u32,
    green_offset: u32,
    green_length: u32,
    blue_offset: u32,
    blue_length: u32,
    transp_offset: u32,
    transp_length: u32,
    backbuf: *mut u32,
    vram: *mut u8,
    vram_size: usize,
    dirty_grid: *mut u8,
    grid_cols: u32,
    grid_rows: u32,
    headless_sim: bool,
}

#[repr(C)]
#[derive(Default)]
struct InputEvent {
    event_type: c_int,
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    buttons: u8,
    keycode: u32,
    ch: c_char,
}

#[repr(C)]
struct LocalTime {
    seconds: c_int,
    minutes: c_int,
    hours: c_int,
    month_day: c_int,
    month: c_int,
    year: c_int,
    week_day: c_int,
    year_day: c_int,
    daylight_saving: c_int,
    utc_offset: c_long,
    zone: *const c_char,
}

const EV_MOUSE_MOVE: c_int = 1;
const EV_MOUSE_DOWN: c_int = 2;
const EV_MOUSE_UP: c_int = 3;
const EV_KEY_DOWN: c_int = 4;

extern "C" {
    fn hal_theme_load(theme: *mut Theme, path: *const c_char);
    fn hal_appearance_load(appearance: *mut Appearance);
    fn hal_console_acquire() -> c_int;
    fn hal_console_release();
    fn hal_pty_spawn(
        master_fd: *mut c_int,
        child_pid: *mut c_int,
        working_directory: *const c_char,
        columns: c_int,
        rows: c_int,
    ) -> c_int;
    fn hal_pty_read(master_fd: c_int, buffer: *mut c_char, capacity: c_int) -> c_int;
    fn hal_pty_write(master_fd: c_int, buffer: *const c_char, length: c_int) -> c_int;
    fn hal_pty_close(master_fd: c_int, child_pid: c_int);
    fn hal_fb_init(fb: *mut Framebuffer, device: *const c_char) -> c_int;
    fn hal_fb_shutdown(fb: *mut Framebuffer);
    fn hal_fb_flush_dirty(fb: *mut Framebuffer);
    fn hal_fb_clear(fb: *mut Framebuffer, color: u32);
    fn hal_fill_rect(fb: *mut Framebuffer, x: c_int, y: c_int, w: c_int, h: c_int, color: u32);
    fn hal_draw_rect(fb: *mut Framebuffer, x: c_int, y: c_int, w: c_int, h: c_int, color: u32);
    fn hal_draw_bevel(
        fb: *mut Framebuffer,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        raised: bool,
        hi: u32,
        lo: u32,
        fill: u32,
    );
    fn hal_draw_text(
        fb: *mut Framebuffer,
        x: c_int,
        y: c_int,
        text: *const c_char,
        fg: u32,
        bg: u32,
        opaque: bool,
    );
    fn hal_input_init(screen_w: c_int, screen_h: c_int) -> c_int;
    fn hal_input_shutdown();
    fn hal_input_poll(event: *mut InputEvent, timeout_ms: c_int) -> c_int;
    fn hal_cursor_load(path: *const c_char) -> c_int;
    fn hal_cursor_set_scale(scale: c_int);
    fn hal_cursor_move(fb: *mut Framebuffer, x: c_int, y: c_int);
    fn hal_cursor_hide(fb: *mut Framebuffer);
    fn time(timer: *mut c_long) -> c_long;
    fn localtime_r(timer: *const c_long, result: *mut LocalTime) -> *mut LocalTime;
}

#[derive(Clone, Copy)]
enum Action {
    Welcome,
    PileManager,
    Terminal,
    PhiEditor,
    External(&'static str, &'static [&'static str]),
}

#[derive(Clone, Copy)]
struct MenuItem {
    label: &'static str,
    glyph: &'static str,
    action: Action,
}

const MENU_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "Welcome Guide",
        glyph: "GUIDE",
        action: Action::Welcome,
    },
    MenuItem {
        label: "Pile Manager",
        glyph: "FILES",
        action: Action::PileManager,
    },
    MenuItem {
        label: "Terminal",
        glyph: "TERM",
        action: Action::Terminal,
    },
    MenuItem {
        label: "Phi Editor",
        glyph: "EDIT",
        action: Action::PhiEditor,
    },
    MenuItem {
        label: "PREEP Task",
        glyph: "TASK",
        action: Action::External("/mn2/apps/preep-task", &[]),
    },
    MenuItem {
        label: "System Monitor",
        glyph: "SYS",
        action: Action::External("/mn2/apps/mn2-sysmon", &[]),
    },
    MenuItem {
        label: "Packages",
        glyph: "PKG",
        action: Action::External("/mn2/apps/mn2-pkgui", &[]),
    },
    MenuItem {
        label: "Appearance",
        glyph: "LOOK",
        action: Action::External("/mn2/apps/mn2-settings", &[]),
    },
    MenuItem {
        label: "Paint",
        glyph: "PAINT",
        action: Action::External("/mn2/apps/mn2-paint", &[]),
    },
    MenuItem {
        label: "Browser",
        glyph: "WEB",
        action: Action::External("/mn2/apps/expidition", &[]),
    },
    MenuItem {
        label: "Lock Screen",
        glyph: "LOCK",
        action: Action::External("/mn2/apps/mn2-lock", &[]),
    },
    MenuItem {
        label: "Log Out",
        glyph: "EXIT",
        action: Action::External("/mn2/apps/mn2-logout", &["logout"]),
    },
];

#[derive(Clone)]
struct FileEntry {
    name: String,
    is_dir: bool,
}

struct PileState {
    path: PathBuf,
    entries: Vec<FileEntry>,
    selected: usize,
    scroll: usize,
    status: String,
}

struct TerminalState {
    master_fd: c_int,
    child_pid: c_int,
    output: Vec<String>,
    cursor_column: usize,
    escape_state: u8,
    escape_sequence: Vec<u8>,
    pending_input: VecDeque<u8>,
}

impl TerminalState {
    fn new(columns: i32, rows: i32) -> Self {
        let cwd = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let cwd_text = cwd.to_string_lossy();
        let cwd_c = c_string(&cwd_text);
        let mut master_fd = -1;
        let mut child_pid = -1;
        let spawned = unsafe {
            hal_pty_spawn(
                &mut master_fd,
                &mut child_pid,
                cwd_c.as_ptr(),
                columns,
                rows,
            )
        };
        let output = if spawned == 0 {
            vec![String::new()]
        } else {
            vec![String::from("Could not start the embedded shell.")]
        };
        Self {
            master_fd,
            child_pid,
            output,
            cursor_column: 0,
            escape_state: 0,
            escape_sequence: Vec::new(),
            pending_input: VecDeque::new(),
        }
    }

    fn process_csi(&mut self) {
        match self.escape_sequence.as_slice() {
            b"2J" | b"3J" => {
                self.output.clear();
                self.output.push(String::new());
                self.cursor_column = 0;
            }
            b"H" | b"1;1H" => self.cursor_column = 0,
            b"K" => {
                if let Some(line) = self.output.last_mut() {
                    line.truncate(self.cursor_column.min(line.len()));
                }
            }
            b"2K" => {
                if let Some(line) = self.output.last_mut() {
                    line.clear();
                }
                self.cursor_column = 0;
            }
            _ => {}
        }
        self.escape_sequence.clear();
    }

    fn append_visible_byte(&mut self, byte: u8) {
        match byte {
            b'\r' => self.cursor_column = 0,
            b'\n' => {
                self.output.push(String::new());
                self.cursor_column = 0;
            }
            8 | 127 => {
                if self.cursor_column > 0 {
                    self.cursor_column -= 1;
                    if let Some(line) = self.output.last_mut() {
                        if self.cursor_column < line.len() {
                            line.remove(self.cursor_column);
                        }
                    }
                }
            }
            b'\t' => {
                let spaces = 8 - self.cursor_column % 8;
                for _ in 0..spaces {
                    self.append_visible_byte(b' ');
                }
            }
            32..=126 | 128..=255 => {
                let ch = if byte.is_ascii() { byte as char } else { '?' };
                if let Some(line) = self.output.last_mut() {
                    if self.cursor_column < line.len() {
                        line.replace_range(
                            self.cursor_column..self.cursor_column + 1,
                            &ch.to_string(),
                        );
                    } else if line.len() < 512 {
                        line.push(ch);
                    }
                    self.cursor_column = (self.cursor_column + 1).min(512);
                }
            }
            _ => {}
        }
    }

    fn feed_output(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match self.escape_state {
                0 if byte == 0x1B => self.escape_state = 1,
                0 => self.append_visible_byte(byte),
                1 => {
                    self.escape_state = match byte {
                        b'[' => 2,
                        b']' => 3,
                        _ => 0,
                    };
                    self.escape_sequence.clear();
                }
                2 => {
                    if self.escape_sequence.len() < 64 {
                        self.escape_sequence.push(byte);
                    } else {
                        self.escape_sequence.clear();
                    }
                    if (0x40..=0x7E).contains(&byte) {
                        self.process_csi();
                        self.escape_state = 0;
                    }
                }
                3 if byte == 0x07 => self.escape_state = 0,
                3 if byte == 0x1B => self.escape_state = 4,
                3 => {}
                4 if byte == b'\\' => self.escape_state = 0,
                4 if byte != 0x1B => self.escape_state = 3,
                4 => {}
                _ => self.escape_state = 0,
            }
        }
        if self.output.len() > 256 {
            let remove = self.output.len() - 256;
            self.output.drain(..remove);
        }
    }

    fn read_pending(&mut self) -> bool {
        let mut changed = self.flush_input();
        if self.master_fd < 0 {
            return changed;
        }
        let mut buffer = [0 as c_char; 4096];
        for _ in 0..8 {
            let count =
                unsafe { hal_pty_read(self.master_fd, buffer.as_mut_ptr(), buffer.len() as c_int) };
            if count == -2 {
                unsafe {
                    hal_pty_close(self.master_fd, self.child_pid);
                }
                self.master_fd = -1;
                self.child_pid = -1;
                self.output.push(String::from("Shell exited."));
                changed = true;
                break;
            }
            if count < 0 {
                self.close_shell();
                self.output.push(String::from("Terminal I/O error."));
                changed = true;
                break;
            }
            if count <= 0 {
                break;
            }
            let bytes =
                unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const u8, count as usize) };
            self.feed_output(bytes);
            changed = true;
        }
        changed
    }

    fn write_key(&mut self, ch: u8) {
        if self.master_fd < 0 {
            return;
        }
        if self.pending_input.len() >= 4096 {
            self.output
                .push(String::from("Terminal input queue is full."));
            return;
        }
        self.pending_input.push_back(ch);
        self.flush_input();
    }

    fn flush_input(&mut self) -> bool {
        let mut changed = false;
        while let Some(byte) = self.pending_input.front().copied() {
            let byte = byte as c_char;
            let result = unsafe { hal_pty_write(self.master_fd, &byte, 1) };
            if result == 1 {
                self.pending_input.pop_front();
            } else if result == 0 {
                break;
            } else {
                self.close_shell();
                self.output.push(String::from("Terminal input failed."));
                changed = true;
                break;
            }
        }
        changed
    }

    fn close_shell(&mut self) {
        if self.master_fd >= 0 || self.child_pid > 0 {
            unsafe {
                hal_pty_close(self.master_fd, self.child_pid);
            }
            self.master_fd = -1;
            self.child_pid = -1;
            self.pending_input.clear();
        }
    }
}

impl Drop for TerminalState {
    fn drop(&mut self) {
        self.close_shell();
    }
}

struct PhiState {
    path: PathBuf,
    lines: Vec<String>,
    cursor_row: usize,
    cursor_column: usize,
    scroll: usize,
    dirty: bool,
    status: String,
}

impl PhiState {
    fn new() -> Self {
        let path = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"))
            .join("untitled.c");
        let (lines, status) = match fs::read_to_string(&path) {
            Ok(contents) => {
                let lines: Vec<String> = contents.lines().map(String::from).collect();
                (
                    if lines.is_empty() {
                        vec![String::new()]
                    } else {
                        lines
                    },
                    format!("Opened {}", path.display()),
                )
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                vec![String::new()],
                String::from("New file; Ctrl+S saves it."),
            ),
            Err(error) => (
                vec![String::new()],
                format!("Could not open {}: {}", path.display(), error),
            ),
        };
        Self {
            path,
            lines,
            cursor_row: 0,
            cursor_column: 0,
            scroll: 0,
            dirty: false,
            status,
        }
    }

    fn save(&mut self) {
        let mut contents = self.lines.join("\n");
        contents.push('\n');
        match fs::write(&self.path, contents) {
            Ok(()) => {
                self.dirty = false;
                self.status = format!("Saved {}", self.path.display());
            }
            Err(error) => self.status = format!("Could not save: {}", error),
        }
    }
}

enum WindowKind {
    Welcome,
    Pile(PileState),
    Terminal(TerminalState),
    Phi(PhiState),
    Preview {
        path: PathBuf,
        lines: Vec<String>,
        scroll: usize,
        status: String,
    },
}

struct Window {
    id: usize,
    title: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    workspace: usize,
    minimized: bool,
    kind: WindowKind,
}

struct Desktop {
    windows: Vec<Window>,
    next_id: usize,
    focused: Option<usize>,
    workspace: usize,
    start_open: bool,
    hover_menu: Option<usize>,
    hover_icon: Option<usize>,
    menu_scroll: usize,
    dragging: Option<(usize, i32, i32)>,
    cursor: (i32, i32),
    status: String,
}

fn c_string(value: &str) -> CString {
    CString::new(value.replace('\0', "")).expect("interior NULs were removed")
}

unsafe fn draw_text(fb: *mut Framebuffer, x: i32, y: i32, value: &str, fg: u32, bg: u32) {
    let text = c_string(value);
    hal_draw_text(fb, x, y, text.as_ptr(), fg, bg, false);
}

fn clamp(value: i32, low: i32, high: i32) -> i32 {
    value.max(low).min(high.max(low))
}

fn screen_size(fb: &Framebuffer) -> (i32, i32) {
    (fb.width as i32, fb.height as i32)
}

fn place_window(fb: &Framebuffer, w: i32, h: i32) -> (i32, i32) {
    let (screen_w, screen_h) = screen_size(fb);
    let x = (screen_w - w) / 2;
    let y = HEADER_H + (screen_h - HEADER_H - TASKBAR_H - h) / 2;
    model::clamp_window_position(x, y, w, h, screen_w, screen_h, HEADER_H + 4, TASKBAR_H)
}

fn new_window_size(fb: &Framebuffer, desired_w: i32, desired_h: i32) -> (i32, i32) {
    let (screen_w, screen_h) = screen_size(fb);
    (
        (screen_w - 24).min(desired_w).max(200),
        (screen_h - 88).min(desired_h).max(128),
    )
}

impl Desktop {
    fn new(fb: &Framebuffer) -> Self {
        let mut desktop = Self {
            windows: Vec::new(),
            next_id: 1,
            focused: None,
            workspace: 0,
            start_open: false,
            hover_menu: None,
            hover_icon: None,
            menu_scroll: 0,
            dragging: None,
            cursor: (fb.width as i32 / 2, fb.height as i32 / 2),
            status: String::from("Welcome to PixelwateDE. Click an icon or open the Pixel menu."),
        };
        desktop.open_welcome(fb);
        desktop
    }

    fn add_window(
        &mut self,
        fb: &Framebuffer,
        title: &str,
        desired_w: i32,
        desired_h: i32,
        kind: WindowKind,
    ) {
        if self.windows.len() >= MAX_WINDOWS {
            self.status = String::from("Close a window before opening another.");
            return;
        }
        let (w, h) = new_window_size(fb, desired_w, desired_h);
        let (x, y) = place_window(fb, w, h);
        let id = self.next_id;
        self.next_id += 1;
        self.windows.push(Window {
            id,
            title: title.to_string(),
            x,
            y,
            w,
            h,
            workspace: self.workspace,
            minimized: false,
            kind,
        });
        self.focused = Some(id);
    }

    fn open_welcome(&mut self, fb: &Framebuffer) {
        if let Some(id) = self
            .windows
            .iter()
            .find(|window| {
                matches!(&window.kind, WindowKind::Welcome) && window.workspace == self.workspace
            })
            .map(|window| window.id)
        {
            if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
                window.minimized = false;
            }
            self.raise(id);
            return;
        }
        self.add_window(fb, "Welcome to PixelwateDE", 500, 306, WindowKind::Welcome);
    }

    fn open_pile(&mut self, fb: &Framebuffer, path: PathBuf) {
        if let Some(id) = self
            .windows
            .iter()
            .find(|window| {
                matches!(&window.kind, WindowKind::Pile(_)) && window.workspace == self.workspace
            })
            .map(|window| window.id)
        {
            if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
                window.minimized = false;
                if let WindowKind::Pile(state) = &mut window.kind {
                    state.path = path;
                    refresh_pile(state);
                }
            }
            self.raise(id);
            return;
        }
        let mut state = PileState {
            path,
            entries: Vec::new(),
            selected: 0,
            scroll: 0,
            status: String::from("Ready"),
        };
        refresh_pile(&mut state);
        self.add_window(fb, "Pile Manager", 620, 400, WindowKind::Pile(state));
    }

    fn open_terminal(&mut self, fb: &Framebuffer) {
        let (width, height) = new_window_size(fb, 680, 430);
        let columns = ((width - 28) / 8).clamp(20, 160);
        let rows = ((height - TITLEBAR_H - 16) / 16).clamp(5, 64);
        self.add_window(
            fb,
            "Terminal",
            680,
            430,
            WindowKind::Terminal(TerminalState::new(columns, rows)),
        );
    }

    fn open_phi(&mut self, fb: &Framebuffer) {
        self.add_window(fb, "Phi Editor", 680, 430, WindowKind::Phi(PhiState::new()));
    }

    fn set_workspace(&mut self, workspace: usize) {
        self.workspace = workspace;
        if !self.windows.iter().any(|window| {
            window.id == self.focused.unwrap_or(usize::MAX)
                && window.workspace == workspace
                && !window.minimized
        }) {
            self.focused = self
                .windows
                .iter()
                .rev()
                .find(|window| window.workspace == workspace && !window.minimized)
                .map(|window| window.id);
        }
    }

    fn raise(&mut self, id: usize) {
        if let Some(index) = self.windows.iter().position(|window| window.id == id) {
            let window = self.windows.remove(index);
            self.windows.push(window);
            self.focused = Some(id);
        }
    }

    fn focused_window_mut(&mut self) -> Option<&mut Window> {
        let id = self.focused?;
        self.windows
            .iter_mut()
            .find(|window| window.id == id && window.workspace == self.workspace)
    }

    fn launch(
        &mut self,
        fb: &mut Framebuffer,
        theme: &mut Theme,
        appearance: &mut Appearance,
        action: Action,
    ) {
        self.start_open = false;
        self.hover_menu = None;
        match action {
            Action::Welcome => self.open_welcome(fb),
            Action::PileManager => {
                let home = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/home/mn2"));
                self.open_pile(fb, home);
            }
            Action::Terminal => self.open_terminal(fb),
            Action::PhiEditor => self.open_phi(fb),
            Action::External(program, args) => {
                self.status = format!(
                    "Opening {}...",
                    program.rsplit('/').next().unwrap_or(program)
                );
                unsafe {
                    hal_cursor_hide(fb);
                    draw_desktop(fb as *mut Framebuffer, theme, self);
                    hal_cursor_move(fb, self.cursor.0, self.cursor.1);
                    hal_fb_flush_dirty(fb);
                }
                let result = Command::new(program).args(args).status();
                match result {
                    Ok(status) if status.success() => {
                        self.status = String::from("Application closed.")
                    }
                    Ok(status) => self.status = format!("Application exited with {}.", status),
                    Err(error) => self.status = format!("Could not launch application: {}", error),
                }
                reload_theme(theme, appearance);
                unsafe {
                    hal_cursor_set_scale(appearance.cursor_scale);
                }
            }
        }
    }
}

fn reload_theme(theme: &mut Theme, appearance: &mut Appearance) {
    let theme_path = c_string("/mn2/config/theme.conf");
    unsafe {
        hal_theme_load(theme, theme_path.as_ptr());
        hal_appearance_load(appearance);
    }
    theme.bg = appearance.bg;
    theme.accent = appearance.accent;
    theme.accent_alt = appearance.accent_alt;
}

fn refresh_pile(state: &mut PileState) {
    let mut entries = Vec::new();
    let mut entry_error = None;
    let read = fs::read_dir(&state.path);
    match read {
        Ok(directory) => {
            for entry in directory {
                match entry {
                    Ok(entry) => {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        if name == "." || name == ".." {
                            continue;
                        }
                        if model::child_path(&state.path, &name).is_none() {
                            continue;
                        }
                        let is_dir = fs::metadata(state.path.join(&name))
                            .map(|metadata| metadata.is_dir())
                            .unwrap_or(false);
                        entries.push(FileEntry { name, is_dir });
                    }
                    Err(error) => entry_error = Some(error),
                }
            }
            entries.sort_by(|a, b| {
                b.is_dir
                    .cmp(&a.is_dir)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
            state.entries = entries;
            state.selected = state.selected.min(state.entries.len().saturating_sub(1));
            state.scroll = 0;
            state.status = entry_error
                .map(|error| format!("Some entries could not be read: {}", error))
                .unwrap_or_else(|| format!("{} item(s)", state.entries.len()));
        }
        Err(error) => {
            state.entries.clear();
            state.selected = 0;
            state.scroll = 0;
            state.status = format!("Cannot open {}: {}", state.path.display(), error);
        }
    }
}

fn location_path(index: usize) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/mn2"));
    match index {
        0 => Some(home),
        1 => Some(PathBuf::from("/")),
        2 => Some(PathBuf::from("/mnt")),
        3 => Some(PathBuf::from("/media")),
        4 => Some(PathBuf::from("/mn2")),
        _ => None,
    }
}

fn open_pile_entry(state: &mut PileState, index: usize) -> Option<(PathBuf, Vec<String>, String)> {
    let entry = state.entries.get(index)?;
    let path = model::child_path(&state.path, &entry.name)?;
    if entry.is_dir {
        state.path = path;
        refresh_pile(state);
        return None;
    }

    let file = match fs::File::open(&path) {
        Ok(file) => file,
        Err(error) => return Some((path, Vec::new(), format!("Cannot read file: {}", error))),
    };
    let mut bytes = Vec::with_capacity(64 * 1024);
    if let Err(error) = file.take(64 * 1024 + 1).read_to_end(&mut bytes) {
        return Some((path, Vec::new(), format!("Cannot read file: {}", error)));
    }
    if bytes.len() > 64 * 1024 {
        return Some((
            path,
            Vec::new(),
            String::from("File is larger than the 64 KiB preview limit."),
        ));
    }
    if bytes.contains(&0) {
        return Some((
            path,
            Vec::new(),
            String::from("Binary file; preview is not available."),
        ));
    }
    let content = String::from_utf8_lossy(&bytes);
    let lines = content.lines().map(str::to_string).collect();
    Some((path, lines, String::from("Text preview (read-only)")))
}

fn draw_icon(
    fb: *mut Framebuffer,
    theme: &Theme,
    x: i32,
    y: i32,
    label: &str,
    glyph: &str,
    hovered: bool,
) {
    let fill = if hovered { MUTED } else { SURFACE };
    unsafe {
        hal_draw_bevel(fb, x + 5, y, 82, 44, true, theme.accent_alt, DARK, fill);
        hal_fill_rect(fb, x + 14, y + 7, 64, 28, theme.accent);
        draw_text(
            fb,
            x + 15 + (64 - glyph.len() as i32 * 8).max(0) / 2,
            y + 14,
            glyph,
            WHITE,
            theme.accent,
        );
        draw_text(fb, x, y + 50, label, theme.text, theme.bg);
        if hovered {
            hal_draw_rect(fb, x + 1, y - 2, 90, 72, theme.accent_alt);
        }
    }
}

unsafe fn draw_logo(fb: *mut Framebuffer, x: i32, y: i32, width: usize, background: u32) {
    let height = width * LOGO_HEIGHT / LOGO_WIDTH;
    for target_y in 0..height {
        let source_y = target_y * LOGO_HEIGHT / height.max(1);
        let mut run_start = 0;
        let mut run_color = None;
        for target_x in 0..=width {
            let color = if target_x == width {
                None
            } else {
                let source_x = target_x * LOGO_WIDTH / width.max(1);
                let offset = (source_y * LOGO_WIDTH + source_x) * 4;
                let alpha = PIXELWATE_LOGO[offset + 3] as u32;
                let red = (PIXELWATE_LOGO[offset] as u32 * alpha
                    + ((background >> 16) & 0xFF) * (255 - alpha)
                    + 127)
                    / 255;
                let green = (PIXELWATE_LOGO[offset + 1] as u32 * alpha
                    + ((background >> 8) & 0xFF) * (255 - alpha)
                    + 127)
                    / 255;
                let blue = (PIXELWATE_LOGO[offset + 2] as u32 * alpha
                    + (background & 0xFF) * (255 - alpha)
                    + 127)
                    / 255;
                Some((red << 16) | (green << 8) | blue)
            };
            if color != run_color {
                if let Some(previous) = run_color {
                    if previous != background {
                        hal_fill_rect(
                            fb,
                            x + run_start as i32,
                            y + target_y as i32,
                            target_x as i32 - run_start as i32,
                            1,
                            previous,
                        );
                    }
                    run_start = target_x;
                }
                run_color = color;
            }
        }
    }
}

fn draw_welcome(fb: *mut Framebuffer, theme: &Theme, window: &Window) {
    let x = window.x + 16;
    let y = window.y + TITLEBAR_H + 14;
    unsafe {
        let mut content_y = y;
        if window.h >= 240 {
            let logo_width = (window.w - 32).clamp(160, LOGO_WIDTH as i32) as usize;
            let logo_height = logo_width * LOGO_HEIGHT / LOGO_WIDTH;
            draw_logo(
                fb,
                window.x + (window.w - logo_width as i32) / 2,
                y,
                logo_width,
                theme.bg,
            );
            content_y += logo_height as i32 + 8;
            draw_text(
                fb,
                x,
                content_y,
                "Runs on Linux tty1; no X11 or Wayland.",
                theme.text,
                SURFACE,
            );
            draw_text(
                fb,
                x,
                content_y + 20,
                "Move windows, switch workspaces, and launch apps.",
                theme.text,
                SURFACE,
            );
            draw_text(
                fb,
                x,
                content_y + 40,
                "Terminal, Phi and Pile Manager open as desktop windows.",
                theme.text,
                SURFACE,
            );
            draw_text(
                fb,
                x,
                content_y + 60,
                "PixelwateDE 1.0 'Rocket' - Code name Rocket.",
                theme.accent_alt,
                SURFACE,
            );
        } else {
            draw_text(
                fb,
                x,
                content_y,
                "PixelwateDE runs directly on tty1.",
                theme.accent_alt,
                SURFACE,
            );
            draw_text(
                fb,
                x,
                content_y + 22,
                "No X11 or Wayland is needed.",
                theme.text,
                SURFACE,
            );
            draw_text(
                fb,
                x,
                content_y + 44,
                "Open Terminal, Phi, or Pile Manager from Pixel Menu.",
                theme.text,
                SURFACE,
            );
        }
        let footer_y = window.y + window.h - 36;
        hal_draw_bevel(
            fb,
            x,
            footer_y,
            190,
            25,
            true,
            theme.accent_alt,
            DARK,
            theme.accent,
        );
        draw_text(
            fb,
            x + 10,
            footer_y + 4,
            "OPEN PILE MANAGER",
            WHITE,
            theme.accent,
        );
        if window.w >= 420 {
            draw_text(
                fb,
                x + 202,
                footer_y + 5,
                "S menu  |  F files  |  1-4 workspaces",
                theme.text,
                SURFACE,
            );
        }
    }
}

fn draw_pile(fb: *mut Framebuffer, theme: &Theme, window: &Window, state: &PileState) {
    let sidebar_w = 116.min((window.w / 3).max(78));
    let top = window.y + TITLEBAR_H + 7;
    let body_h = window.h - TITLEBAR_H - 48;
    let list_x = window.x + sidebar_w + 12;
    let list_w = window.w - sidebar_w - 20;
    unsafe {
        hal_draw_bevel(
            fb,
            window.x + 8,
            top,
            window.w - 16,
            25,
            true,
            theme.border,
            DARK,
            SURFACE,
        );
        draw_text(fb, window.x + 14, top + 4, "UP", theme.accent_alt, SURFACE);
        draw_text(
            fb,
            window.x + 46,
            top + 4,
            "REFRESH",
            theme.accent_alt,
            SURFACE,
        );
        let display_path = state.path.to_string_lossy();
        let path_label: String = display_path
            .chars()
            .rev()
            .take((window.w as usize / 8).saturating_sub(18))
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        draw_text(
            fb,
            window.x + 126,
            top + 4,
            &path_label,
            theme.text,
            SURFACE,
        );

        hal_draw_bevel(
            fb,
            window.x + 8,
            top + 31,
            sidebar_w,
            body_h,
            true,
            theme.border,
            DARK,
            theme.surface,
        );
        for (index, label) in ["Home", "System /", "Mounts", "Media", "MN2 files"]
            .iter()
            .enumerate()
        {
            let row_y = top + 39 + index as i32 * 25;
            if row_y + 18 > top + 31 + body_h {
                break;
            }
            draw_text(
                fb,
                window.x + 17,
                row_y,
                label,
                if index == 0 {
                    theme.accent_alt
                } else {
                    theme.text
                },
                theme.surface,
            );
        }

        hal_draw_bevel(
            fb,
            list_x,
            top + 31,
            list_w,
            body_h,
            false,
            theme.border,
            DARK,
            theme.bg,
        );
        let row_h = 19;
        let rows = ((body_h - 34) / row_h).max(1) as usize;
        let mut visible_start = state.scroll;
        if state.selected < visible_start {
            visible_start = state.selected;
        }
        let visible_end = (visible_start + rows).min(state.entries.len());
        for (visible_row, entry_index) in (visible_start..visible_end).enumerate() {
            let row_y = top + 38 + visible_row as i32 * row_h;
            let entry = &state.entries[entry_index];
            let row_bg = if entry_index == state.selected {
                MUTED
            } else {
                theme.bg
            };
            if entry_index == state.selected {
                hal_fill_rect(fb, list_x + 3, row_y - 2, list_w - 6, row_h, row_bg);
            }
            let marker = if entry.is_dir { "[DIR]" } else { "     " };
            let limit = ((list_w - 66).max(8) / 8) as usize;
            let mut name = entry.name.clone();
            if name.chars().count() > limit {
                name = format!(
                    "{}...",
                    name.chars()
                        .take(limit.saturating_sub(3))
                        .collect::<String>()
                );
            }
            draw_text(fb, list_x + 8, row_y, marker, theme.accent_alt, row_bg);
            draw_text(fb, list_x + 52, row_y, &name, theme.text, row_bg);
        }
        let bottom = top + 31 + body_h - 18;
        draw_text(
            fb,
            window.x + 12,
            bottom,
            &state.status,
            theme.accent_alt,
            SURFACE,
        );
        draw_text(
            fb,
            list_x + 6,
            bottom,
            "Click to open  |  J/K select  Enter open",
            theme.text,
            theme.bg,
        );
    }
}

fn draw_preview(
    fb: *mut Framebuffer,
    theme: &Theme,
    window: &Window,
    path: &Path,
    lines: &[String],
    scroll: usize,
    status: &str,
) {
    unsafe {
        let count = ((window.h - TITLEBAR_H - 42) / 17).max(1) as usize;
        for (row, line) in lines.iter().skip(scroll).take(count).enumerate() {
            let limit = ((window.w - 36).max(8) / 8) as usize;
            let visible: String = line.chars().take(limit).collect();
            draw_text(
                fb,
                window.x + 14,
                window.y + TITLEBAR_H + 12 + row as i32 * 17,
                &visible,
                theme.text,
                SURFACE,
            );
        }
        let footer = format!("{}  |  J/K scroll  |  Read-only", status);
        let path_y = window.y + window.h - 35;
        draw_text(
            fb,
            window.x + 12,
            path_y,
            &footer,
            theme.accent_alt,
            SURFACE,
        );
        let short_path: String = path
            .to_string_lossy()
            .chars()
            .take(((window.w - 24).max(8) / 8) as usize)
            .collect();
        draw_text(
            fb,
            window.x + 12,
            path_y + 16,
            &short_path,
            theme.text,
            SURFACE,
        );
    }
}

fn draw_terminal(fb: *mut Framebuffer, theme: &Theme, window: &Window, state: &TerminalState) {
    let x = window.x + 8;
    let top = window.y + TITLEBAR_H + 8;
    let width = window.w - 16;
    let bottom = window.y + window.h - 8;
    let output_rows = ((bottom - top) / 16).max(1) as usize;
    let columns = ((width - 12) / 8).max(1) as usize;
    let first = state.output.len().saturating_sub(output_rows);
    unsafe {
        hal_fill_rect(fb, x, top, width, bottom - top, DARK);
        for (row, line) in state.output.iter().skip(first).enumerate() {
            let clipped: String = line.chars().take(columns).collect();
            draw_text(fb, x + 6, top + row as i32 * 16, &clipped, theme.text, DARK);
        }
        if state.output.len() <= output_rows {
            let cursor_row = state.output.len().saturating_sub(1);
            if state.cursor_column < columns {
                hal_fill_rect(
                    fb,
                    x + 6 + state.cursor_column as i32 * 8,
                    top + cursor_row as i32 * 16 + 1,
                    2,
                    13,
                    theme.accent,
                );
            }
        }
    }
}

fn draw_phi(fb: *mut Framebuffer, theme: &Theme, window: &Window, state: &PhiState) {
    let x = window.x + 8;
    let top = window.y + TITLEBAR_H + 8;
    let width = window.w - 16;
    let bottom = window.y + window.h - 32;
    let rows = ((bottom - top) / 16).max(1) as usize;
    let columns = ((width - 48) / 8).max(1) as usize;
    let visible_cursor =
        state.cursor_row >= state.scroll && state.cursor_row < state.scroll.saturating_add(rows);
    unsafe {
        hal_fill_rect(fb, x, top, width, bottom - top, DARK);
        for row in 0..rows {
            let line_index = state.scroll + row;
            if line_index >= state.lines.len() {
                break;
            }
            let y = top + row as i32 * 16;
            if line_index == state.cursor_row {
                hal_fill_rect(fb, x, y, width, 16, SURFACE);
            }
            draw_text(
                fb,
                x + 4,
                y,
                &format!("{:>3}", line_index + 1),
                theme.accent_alt,
                DARK,
            );
            let clipped: String = state.lines[line_index].chars().take(columns).collect();
            draw_text(fb, x + 36, y, &clipped, theme.text, DARK);
            if line_index == state.cursor_row && visible_cursor {
                let cursor_column = state.cursor_column.min(columns);
                hal_fill_rect(
                    fb,
                    x + 36 + cursor_column as i32 * 8,
                    y + 1,
                    2,
                    13,
                    theme.accent,
                );
            }
        }
        hal_fill_rect(fb, x, bottom + 2, width, 18, SURFACE);
        let dirty = if state.dirty { " *" } else { "" };
        let status = format!("{}{}  Ctrl+S save  Ctrl+Q close", state.status, dirty);
        let clipped: String = status.chars().take((width / 8) as usize).collect();
        draw_text(fb, x + 4, bottom + 3, &clipped, theme.accent_alt, SURFACE);
    }
}

fn draw_window(fb: *mut Framebuffer, theme: &Theme, window: &Window, focused: bool) {
    let title_color = if focused { theme.accent } else { MUTED };
    unsafe {
        hal_draw_bevel(
            fb,
            window.x,
            window.y,
            window.w,
            window.h,
            true,
            theme.accent_alt,
            DARK,
            SURFACE,
        );
        hal_fill_rect(
            fb,
            window.x + 2,
            window.y + 2,
            window.w - 4,
            TITLEBAR_H,
            title_color,
        );
        let title: String = window
            .title
            .chars()
            .take(((window.w - 64).max(8) / 8) as usize)
            .collect();
        draw_text(fb, window.x + 9, window.y + 5, &title, WHITE, title_color);
        hal_draw_bevel(
            fb,
            window.x + window.w - 46,
            window.y + 5,
            18,
            17,
            true,
            theme.border,
            DARK,
            SURFACE,
        );
        draw_text(
            fb,
            window.x + window.w - 42,
            window.y + 5,
            "-",
            theme.text,
            SURFACE,
        );
        hal_draw_bevel(
            fb,
            window.x + window.w - 24,
            window.y + 5,
            18,
            17,
            true,
            theme.border,
            DARK,
            SURFACE,
        );
        draw_text(
            fb,
            window.x + window.w - 20,
            window.y + 5,
            "X",
            theme.text,
            SURFACE,
        );
    }

    match &window.kind {
        WindowKind::Welcome => draw_welcome(fb, theme, window),
        WindowKind::Pile(state) => draw_pile(fb, theme, window, state),
        WindowKind::Terminal(state) => draw_terminal(fb, theme, window, state),
        WindowKind::Phi(state) => draw_phi(fb, theme, window, state),
        WindowKind::Preview {
            path,
            lines,
            scroll,
            status,
        } => draw_preview(fb, theme, window, path, lines, *scroll, status),
    }
}

fn menu_visible_rows(height: i32) -> usize {
    ((height - HEADER_H - TASKBAR_H - 30) / MENU_ROW_H).max(1) as usize
}

fn menu_top(height: i32, rows: usize) -> i32 {
    (height - TASKBAR_H - rows as i32 * MENU_ROW_H - 14).max(HEADER_H + 2)
}

fn local_clock() -> String {
    unsafe {
        let mut timestamp: c_long = 0;
        let mut local_time: LocalTime = std::mem::zeroed();
        if time(&mut timestamp) != -1 && !localtime_r(&timestamp, &mut local_time).is_null() {
            format!("{:02}:{:02}", local_time.hours, local_time.minutes)
        } else {
            String::from("--:--")
        }
    }
}

fn draw_desktop(fb: *mut Framebuffer, theme: &Theme, desktop: &Desktop) {
    let (width, height) = unsafe { screen_size(&*fb) };
    let taskbar_y = height - TASKBAR_H;
    unsafe {
        hal_fb_clear(fb, theme.bg);
        for y in (HEADER_H + 4..taskbar_y).step_by(32) {
            for x in (112..width).step_by(32) {
                hal_fill_rect(fb, x, y, 2, 2, 0x252126);
            }
        }

        hal_fill_rect(fb, 0, 0, width, HEADER_H, SURFACE);
        hal_fill_rect(fb, 0, HEADER_H - 3, width, 3, theme.accent);
        hal_fill_rect(fb, 10, 7, 19, 19, theme.accent);
        hal_fill_rect(fb, 14, 11, 11, 11, WHITE);
        hal_fill_rect(fb, 17, 8, 5, 17, theme.accent);
        draw_text(fb, 36, 4, "PIXELWATEDE", WHITE, SURFACE);
        let tagline = if width >= 500 {
            "PIXELATED DESKTOP FOR TELETYPEWRITERS"
        } else if width < 400 {
            "TTY DESKTOP"
        } else {
            "TTY PIXEL DESKTOP"
        };
        draw_text(fb, 36, 21, tagline, theme.accent_alt, SURFACE);
        for workspace in 0..4 {
            let tx = width - 150 + workspace as i32 * 34;
            if tx + 28 > width - 4 {
                continue;
            }
            let fill = if desktop.workspace == workspace as usize {
                theme.accent
            } else {
                DARK
            };
            hal_draw_bevel(
                fb,
                tx,
                8,
                27,
                24,
                desktop.workspace != workspace as usize,
                theme.accent_alt,
                DARK,
                fill,
            );
            draw_text(fb, tx + 9, 12, &format!("{}", workspace + 1), WHITE, fill);
        }

        let icons = [
            ("Pile Manager", "PILE"),
            ("Welcome", "HELLO"),
            ("Terminal", "TERM"),
            ("Phi Editor", "EDIT"),
        ];
        let visible_icons =
            ((taskbar_y - HEADER_H - 80) / 82 + 1).clamp(0, icons.len() as i32) as usize;
        for (index, (label, glyph)) in icons.iter().take(visible_icons).enumerate() {
            draw_icon(
                fb,
                theme,
                14,
                HEADER_H + 16 + index as i32 * 82,
                label,
                glyph,
                desktop.hover_icon == Some(index),
            );
        }

        if width >= 520 && height >= 330 {
            let x = width - 224;
            let y = height - TASKBAR_H - 100;
            hal_draw_bevel(fb, x, y, 206, 76, true, theme.accent_alt, DARK, SURFACE);
            hal_fill_rect(fb, x + 8, y + 9, 5, 58, theme.accent);
            draw_text(fb, x + 24, y + 12, "PIXELWATEDE", theme.accent_alt, SURFACE);
            draw_text(fb, x + 24, y + 34, "TTY PIXEL DESKTOP", theme.text, SURFACE);
            let status: String = desktop.status.chars().take(23).collect();
            draw_text(fb, x + 24, y + 52, &status, theme.accent_alt, SURFACE);
        }

        for window in desktop
            .windows
            .iter()
            .filter(|window| window.workspace == desktop.workspace && !window.minimized)
        {
            draw_window(fb, theme, window, desktop.focused == Some(window.id));
        }

        hal_draw_bevel(
            fb,
            0,
            taskbar_y,
            width,
            TASKBAR_H,
            true,
            theme.accent_alt,
            DARK,
            0x24242A,
        );
        hal_draw_bevel(
            fb,
            4,
            taskbar_y + 3,
            92,
            TASKBAR_H - 6,
            !desktop.start_open,
            theme.accent_alt,
            DARK,
            theme.accent,
        );
        draw_text(fb, 14, taskbar_y + 10, "PIXEL MENU", WHITE, theme.accent);
        let mut tx = 104;
        for window in desktop
            .windows
            .iter()
            .filter(|window| window.workspace == desktop.workspace)
        {
            if tx + 110 >= width - 78 {
                break;
            }
            let fill = if desktop.focused == Some(window.id) && !window.minimized {
                theme.accent
            } else {
                DARK
            };
            hal_draw_bevel(
                fb,
                tx,
                taskbar_y + 3,
                106,
                TASKBAR_H - 6,
                fill == DARK,
                theme.accent_alt,
                DARK,
                fill,
            );
            let title: String = window.title.chars().take(11).collect();
            draw_text(fb, tx + 6, taskbar_y + 10, &title, WHITE, fill);
            tx += 110;
        }
        let clock = local_clock();
        hal_draw_bevel(
            fb,
            width - 72,
            taskbar_y + 3,
            68,
            TASKBAR_H - 6,
            false,
            theme.accent_alt,
            DARK,
            DARK,
        );
        draw_text(fb, width - 62, taskbar_y + 10, &clock, WHITE, DARK);

        if desktop.start_open {
            let rows = menu_visible_rows(height).min(MENU_ITEMS.len());
            let top = menu_top(height, rows);
            let start = desktop
                .menu_scroll
                .min(MENU_ITEMS.len().saturating_sub(rows));
            hal_draw_bevel(
                fb,
                4,
                top,
                258,
                rows as i32 * MENU_ROW_H + 12,
                true,
                theme.accent_alt,
                DARK,
                SURFACE,
            );
            hal_fill_rect(fb, 9, top + 6, 24, rows as i32 * MENU_ROW_H, theme.accent);
            for row in 0..rows {
                let index = start + row;
                let iy = top + 6 + row as i32 * MENU_ROW_H;
                let fill = if desktop.hover_menu == Some(index) {
                    MUTED
                } else {
                    SURFACE
                };
                if desktop.hover_menu == Some(index) {
                    hal_fill_rect(fb, 36, iy, 220, MENU_ROW_H, fill);
                }
                draw_text(
                    fb,
                    42,
                    iy + 3,
                    MENU_ITEMS[index].glyph,
                    theme.accent_alt,
                    fill,
                );
                draw_text(fb, 100, iy + 3, MENU_ITEMS[index].label, theme.text, fill);
            }
        }
    }
}

fn hit_icon(x: i32, y: i32, height: i32) -> Option<usize> {
    let icons = ["Pile Manager", "Welcome", "Terminal", "Phi Editor"];
    let visible =
        ((height - HEADER_H - TASKBAR_H - 80) / 82 + 1).clamp(0, icons.len() as i32) as usize;
    (0..visible).find(|index| {
        let top = HEADER_H + 16 + *index as i32 * 82;
        x >= 14 && x < 104 && y >= top - 2 && y < top + 70
    })
}

fn window_at(desktop: &Desktop, x: i32, y: i32) -> Option<usize> {
    desktop
        .windows
        .iter()
        .rev()
        .find(|window| {
            window.workspace == desktop.workspace
                && !window.minimized
                && x >= window.x
                && x < window.x + window.w
                && y >= window.y
                && y < window.y + window.h
        })
        .map(|window| window.id)
}

fn select_pile_entry(
    state: &mut PileState,
    index: usize,
) -> Option<(PathBuf, Vec<String>, String)> {
    if index >= state.entries.len() {
        return None;
    }
    state.selected = index;
    open_pile_entry(state, index)
}

fn open_selected_entry(desktop: &mut Desktop, fb: &Framebuffer, index: usize) {
    let result = desktop.focused_window_mut().and_then(|window| {
        if let WindowKind::Pile(state) = &mut window.kind {
            select_pile_entry(state, index)
        } else {
            None
        }
    });
    if let Some((path, lines, status)) = result {
        add_preview_window(desktop, fb, path, lines, status);
    }
}

fn add_preview_window(
    desktop: &mut Desktop,
    fb: &Framebuffer,
    path: PathBuf,
    lines: Vec<String>,
    status: String,
) {
    if desktop.windows.len() >= MAX_WINDOWS {
        desktop.status = String::from("Close a window before opening a preview.");
        return;
    }
    let title = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("File preview"));
    let (w, h) = new_window_size(fb, 620, 400);
    let (x, y) = place_window(fb, w, h);
    let id = desktop.next_id;
    desktop.next_id += 1;
    desktop.windows.push(Window {
        id,
        title,
        x,
        y,
        w,
        h,
        workspace: desktop.workspace,
        minimized: false,
        kind: WindowKind::Preview {
            path,
            lines,
            scroll: 0,
            status,
        },
    });
    desktop.focused = Some(id);
}

fn previous_char_column(line: &str, column: usize) -> usize {
    line[..column.min(line.len())]
        .char_indices()
        .last()
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn next_char_column(line: &str, column: usize) -> usize {
    line.char_indices()
        .find(|(index, _)| *index > column)
        .map(|(index, _)| index)
        .unwrap_or(line.len())
}

fn handle_terminal_key(state: &mut TerminalState, ch: u8) {
    state.write_key(ch);
}

fn poll_terminal_outputs(desktop: &mut Desktop) -> bool {
    let mut changed = false;
    for window in &mut desktop.windows {
        if let WindowKind::Terminal(state) = &mut window.kind {
            changed |= state.read_pending();
        }
    }
    changed
}

fn handle_phi_key(state: &mut PhiState, ch: u8) -> bool {
    match ch {
        17 => return true,
        19 => state.save(),
        2 => {
            state.cursor_column =
                previous_char_column(&state.lines[state.cursor_row], state.cursor_column);
        }
        6 => {
            state.cursor_column =
                next_char_column(&state.lines[state.cursor_row], state.cursor_column);
        }
        16 => state.cursor_row = state.cursor_row.saturating_sub(1),
        14 => state.cursor_row = (state.cursor_row + 1).min(state.lines.len() - 1),
        8 | 127 => {
            (state.cursor_row, state.cursor_column) =
                model::backspace_editor(&mut state.lines, state.cursor_row, state.cursor_column);
            state.dirty = true;
        }
        b'\r' | b'\n' if state.lines.len() < 2048 => {
            (state.cursor_row, state.cursor_column) =
                model::split_editor_line(&mut state.lines, state.cursor_row, state.cursor_column);
            state.dirty = true;
        }
        b'\t' => {
            for _ in 0..4 {
                state.cursor_column = model::insert_editor_char(
                    &mut state.lines,
                    state.cursor_row,
                    state.cursor_column,
                    ' ',
                );
            }
            state.dirty = true;
        }
        32..=126 if state.lines[state.cursor_row].len() < 256 => {
            state.cursor_column = model::insert_editor_char(
                &mut state.lines,
                state.cursor_row,
                state.cursor_column,
                ch as char,
            );
            state.dirty = true;
        }
        _ => {}
    }
    let rows = 20;
    if state.cursor_row < state.scroll {
        state.scroll = state.cursor_row;
    } else if state.cursor_row >= state.scroll + rows {
        state.scroll = state.cursor_row + 1 - rows;
    }
    false
}

fn handle_embedded_key(desktop: &mut Desktop, ch: u8) -> bool {
    let Some(id) = desktop.focused else {
        return false;
    };
    let should_close = {
        let Some(window) = desktop
            .windows
            .iter_mut()
            .find(|window| window.id == id && window.workspace == desktop.workspace)
        else {
            return false;
        };
        match &mut window.kind {
            WindowKind::Terminal(state) => {
                if ch == 17 {
                    true
                } else {
                    handle_terminal_key(state, ch);
                    return true;
                }
            }
            WindowKind::Phi(state) => handle_phi_key(state, ch),
            _ => return false,
        }
    };
    if should_close {
        desktop.windows.retain(|window| window.id != id);
        desktop.focused = desktop
            .windows
            .iter()
            .rev()
            .find(|window| window.workspace == desktop.workspace && !window.minimized)
            .map(|window| window.id);
    }
    true
}

fn handle_key(
    desktop: &mut Desktop,
    fb: &mut Framebuffer,
    theme: &mut Theme,
    appearance: &mut Appearance,
    ch: u8,
) {
    if handle_embedded_key(desktop, ch) {
        return;
    }

    if desktop.start_open {
        let rows = menu_visible_rows(fb.height as i32).min(MENU_ITEMS.len());
        let max_start = MENU_ITEMS.len().saturating_sub(rows);
        match ch {
            b'\x1b' => {
                desktop.start_open = false;
                desktop.hover_menu = None;
            }
            b'j' => {
                let current = desktop.hover_menu.unwrap_or(desktop.menu_scroll);
                let next = (current + 1).min(MENU_ITEMS.len() - 1);
                if next >= desktop.menu_scroll + rows {
                    desktop.menu_scroll = (next + 1 - rows).min(max_start);
                }
                desktop.hover_menu = Some(next);
            }
            b'k' => {
                let current = desktop.hover_menu.unwrap_or(desktop.menu_scroll);
                let next = current.saturating_sub(1);
                if next < desktop.menu_scroll {
                    desktop.menu_scroll = next;
                }
                desktop.hover_menu = Some(next);
            }
            b'\n' | b'\r' => {
                if let Some(item) = desktop
                    .hover_menu
                    .and_then(|index| MENU_ITEMS.get(index))
                    .copied()
                {
                    desktop.launch(fb, theme, appearance, item.action);
                }
            }
            _ => {}
        }
        return;
    }

    match ch {
        b'\x1b' => {
            if let Some(window) = desktop.focused_window_mut() {
                if let WindowKind::Pile(state) = &mut window.kind {
                    if let Some(parent) = state.path.parent() {
                        state.path = parent.to_path_buf();
                        refresh_pile(state);
                    }
                }
            }
        }
        b's' | b'S' => {
            desktop.start_open = true;
            desktop.menu_scroll = 0;
            desktop.hover_menu = Some(0);
        }
        b'f' | b'F' => {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/home/mn2"));
            desktop.open_pile(fb, home);
        }
        b'g' | b'G' => desktop.open_welcome(fb),
        b'1'..=b'4' => desktop.set_workspace((ch - b'1') as usize),
        b'q' | b'Q' => {
            if let Some(id) = desktop.focused {
                desktop.windows.retain(|window| window.id != id);
                desktop.focused = desktop
                    .windows
                    .iter()
                    .rev()
                    .find(|window| window.workspace == desktop.workspace && !window.minimized)
                    .map(|window| window.id);
            }
        }
        b'j' | b'k' | b'\n' | b'\r' | 8 | 127 => {
            let mut open_index = None;
            if let Some(window) = desktop.focused_window_mut() {
                match &mut window.kind {
                    WindowKind::Pile(state) => match ch {
                        b'j' => {
                            if !state.entries.is_empty() {
                                state.selected = (state.selected + 1).min(state.entries.len() - 1);
                            }
                            let rows = ((window.h - TITLEBAR_H - 80) / 19).max(1) as usize;
                            if state.selected >= state.scroll + rows {
                                state.scroll = state.selected + 1 - rows;
                            }
                        }
                        b'k' => {
                            state.selected = state.selected.saturating_sub(1);
                            state.scroll = state.scroll.min(state.selected);
                        }
                        b'\n' | b'\r' => {
                            open_index = Some(state.selected);
                        }
                        8 | 127 => {
                            if let Some(parent) = state.path.parent() {
                                state.path = parent.to_path_buf();
                                refresh_pile(state);
                            }
                        }
                        _ => {}
                    },
                    WindowKind::Preview { lines, scroll, .. } => match ch {
                        b'j' => *scroll = (*scroll + 1).min(lines.len().saturating_sub(1)),
                        b'k' => *scroll = scroll.saturating_sub(1),
                        _ => {}
                    },
                    WindowKind::Terminal(_) | WindowKind::Phi(_) => {}
                    WindowKind::Welcome => {}
                }
            }
            if let Some(index) = open_index {
                open_selected_entry(desktop, fb, index);
            }
        }
        _ => {}
    }
}

fn handle_mouse_down(
    desktop: &mut Desktop,
    fb: &mut Framebuffer,
    theme: &mut Theme,
    appearance: &mut Appearance,
    x: i32,
    y: i32,
) {
    let (width, height) = screen_size(fb);
    let taskbar_y = height - TASKBAR_H;

    if y >= taskbar_y {
        if x >= 4 && x < 96 {
            desktop.start_open = !desktop.start_open;
            desktop.hover_menu = if desktop.start_open {
                Some(desktop.menu_scroll)
            } else {
                None
            };
            return;
        }
        let mut task_x = 104;
        let mut activate_id = None;
        for window in desktop
            .windows
            .iter()
            .filter(|window| window.workspace == desktop.workspace)
        {
            if task_x + 110 >= width - 78 {
                break;
            }
            if x >= task_x && x < task_x + 106 {
                activate_id = Some(window.id);
                break;
            }
            task_x += 110;
        }
        if let Some(id) = activate_id {
            if let Some(window) = desktop.windows.iter_mut().find(|window| window.id == id) {
                window.minimized = false;
            }
            desktop.raise(id);
        }
        return;
    }

    if desktop.start_open {
        let rows = menu_visible_rows(height).min(MENU_ITEMS.len());
        let top = menu_top(height, rows);
        let row = ((y - top - 6) / MENU_ROW_H) as usize;
        if x >= 36 && x < 260 && y >= top + 6 && row < rows {
            let index = desktop.menu_scroll + row;
            if let Some(item) = MENU_ITEMS.get(index).copied() {
                desktop.launch(fb, theme, appearance, item.action);
            }
        } else {
            desktop.start_open = false;
            desktop.hover_menu = None;
        }
        return;
    }

    if y < HEADER_H && x >= width - 150 {
        let workspace = ((x - (width - 150)) / 34) as usize;
        if workspace < 4 {
            desktop.set_workspace(workspace);
        }
        return;
    }

    if window_at(desktop, x, y).is_none() {
        if let Some(icon) = hit_icon(x, y, height) {
            let action = match icon {
                0 => Action::PileManager,
                1 => Action::Welcome,
                2 => Action::Terminal,
                _ => Action::PhiEditor,
            };
            desktop.launch(fb, theme, appearance, action);
            return;
        }
    }

    if let Some(id) = window_at(desktop, x, y) {
        desktop.raise(id);
        let Some((win_x, win_y, win_w, win_h, welcome)) = desktop
            .windows
            .iter()
            .find(|window| window.id == id)
            .map(|window| {
                (
                    window.x,
                    window.y,
                    window.w,
                    window.h,
                    matches!(&window.kind, WindowKind::Welcome),
                )
            })
        else {
            return;
        };
        if y < win_y + TITLEBAR_H {
            if x >= win_x + win_w - 25 {
                desktop.windows.retain(|candidate| candidate.id != id);
                desktop.focused = desktop
                    .windows
                    .iter()
                    .rev()
                    .find(|candidate| {
                        candidate.workspace == desktop.workspace && !candidate.minimized
                    })
                    .map(|candidate| candidate.id);
            } else if x >= win_x + win_w - 48 {
                if let Some(window) = desktop.windows.iter_mut().find(|window| window.id == id) {
                    window.minimized = true;
                }
                desktop.focused = desktop
                    .windows
                    .iter()
                    .rev()
                    .find(|candidate| {
                        candidate.workspace == desktop.workspace && !candidate.minimized
                    })
                    .map(|candidate| candidate.id);
            } else {
                desktop.dragging = Some((id, x - win_x, y - win_y));
            }
            return;
        }

        if welcome {
            let button_y = win_y + win_h - 36;
            if y >= button_y && y < button_y + 26 && x >= win_x + 16 && x < win_x + 206 {
                let home = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/home/mn2"));
                desktop.open_pile(fb, home);
            }
            return;
        }

        let mut preview = None;
        if let Some(window) = desktop.windows.iter_mut().find(|window| window.id == id) {
            if let WindowKind::Pile(state) = &mut window.kind {
                let top = win_y + TITLEBAR_H + 7;
                let sidebar_w = 116.min((win_w / 3).max(78));
                if y >= top && y < top + 25 {
                    if x < win_x + 43 {
                        if let Some(parent) = state.path.parent() {
                            state.path = parent.to_path_buf();
                            refresh_pile(state);
                        }
                    } else if x < win_x + 116 {
                        refresh_pile(state);
                    }
                } else if y >= top + 31 && x < win_x + sidebar_w + 8 {
                    let index = ((y - top - 39) / 25).max(0) as usize;
                    if let Some(path) = location_path(index) {
                        state.path = path;
                        refresh_pile(state);
                    }
                } else if y >= top + 31 && x >= win_x + sidebar_w + 8 {
                    let row = ((y - top - 38) / 19).max(0) as usize;
                    let rows = ((win_h - TITLEBAR_H - 88) / 19).max(1) as usize;
                    if row < rows {
                        let index = state.scroll + row;
                        if index < state.entries.len() {
                            preview = select_pile_entry(state, index);
                        }
                    }
                }
            }
        }
        if let Some((path, lines, status)) = preview {
            add_preview_window(desktop, fb, path, lines, status);
        }
    }
}

fn handle_mouse_move(desktop: &mut Desktop, fb: &mut Framebuffer, x: i32, y: i32) -> bool {
    let (width, height) = screen_size(fb);
    desktop.cursor = (clamp(x, 0, width - 1), clamp(y, 0, height - 1));
    let old_icon = desktop.hover_icon;
    let old_menu = desktop.hover_menu;
    desktop.hover_icon = hit_icon(x, y, height);
    desktop.hover_menu = None;
    if desktop.start_open {
        let rows = menu_visible_rows(height).min(MENU_ITEMS.len());
        let top = menu_top(height, rows);
        let row = ((y - top - 6) / MENU_ROW_H) as usize;
        if x >= 36 && x < 260 && y >= top + 6 && row < rows {
            desktop.hover_menu = Some(desktop.menu_scroll + row);
        }
    }
    if let Some((id, dx, dy)) = desktop.dragging {
        if let Some(window) = desktop.windows.iter_mut().find(|window| window.id == id) {
            let (new_x, new_y) = model::clamp_window_position(
                x - dx,
                y - dy,
                window.w,
                window.h,
                width,
                height,
                HEADER_H,
                TASKBAR_H,
            );
            window.x = new_x;
            window.y = new_y;
        }
        return true;
    }
    old_icon != desktop.hover_icon || old_menu != desktop.hover_menu
}

fn run_desktop() -> Result<(), String> {
    if unsafe { hal_console_acquire() } != 0 {
        return Err(String::from(
            "Could not take graphics-mode ownership of the active Linux tty.",
        ));
    }

    let mut fb: Framebuffer = unsafe { std::mem::zeroed() };
    fb.fb_fd = -1;
    let fb_device = c_string("/dev/fb0");
    if unsafe { hal_fb_init(&mut fb, fb_device.as_ptr()) } != 0 {
        unsafe {
            hal_console_release();
        }
        return Err(String::from("Could not initialize the Linux framebuffer."));
    }
    if fb.headless_sim {
        unsafe {
            hal_fb_shutdown(&mut fb);
            hal_console_release();
        }
        return Err(String::from(
            "PixelwateDE needs an active /dev/fb0 Linux framebuffer on this tty.",
        ));
    }

    let (width, height) = screen_size(&fb);
    if unsafe { hal_input_init(width, height) } != 0 {
        unsafe {
            hal_input_shutdown();
            hal_fb_shutdown(&mut fb);
            hal_console_release();
        }
        return Err(String::from(
            "No readable mouse device was found; PixelwateDE requires a pointer.",
        ));
    }

    let mut theme: Theme = unsafe { std::mem::zeroed() };
    let mut appearance: Appearance = unsafe { std::mem::zeroed() };
    reload_theme(&mut theme, &mut appearance);
    let cursor_path = c_string("/mn2/config/cursors/default.mn2cur");
    unsafe {
        let _ = hal_cursor_load(cursor_path.as_ptr());
        hal_cursor_set_scale(appearance.cursor_scale);
    }

    let mut desktop = Desktop::new(&fb);
    let mut redraw = true;
    let mut displayed_clock = local_clock();
    loop {
        if poll_terminal_outputs(&mut desktop) {
            redraw = true;
        }
        if redraw {
            unsafe {
                hal_cursor_hide(&mut fb);
                draw_desktop(&mut fb, &theme, &desktop);
                hal_cursor_move(&mut fb, desktop.cursor.0, desktop.cursor.1);
                hal_fb_flush_dirty(&mut fb);
            }
            redraw = false;
        }

        let mut event = InputEvent::default();
        if unsafe { hal_input_poll(&mut event, 250) } <= 0 {
            let current_clock = local_clock();
            if current_clock != displayed_clock {
                displayed_clock = current_clock;
                redraw = true;
            }
            continue;
        }
        displayed_clock = local_clock();
        match event.event_type {
            EV_MOUSE_MOVE => {
                if handle_mouse_move(&mut desktop, &mut fb, event.x, event.y) {
                    redraw = true;
                } else if desktop.dragging.is_none() {
                    unsafe {
                        hal_cursor_move(&mut fb, desktop.cursor.0, desktop.cursor.1);
                        hal_fb_flush_dirty(&mut fb);
                    }
                }
            }
            EV_MOUSE_DOWN if event.buttons & 1 != 0 => {
                handle_mouse_down(
                    &mut desktop,
                    &mut fb,
                    &mut theme,
                    &mut appearance,
                    event.x,
                    event.y,
                );
                redraw = true;
            }
            EV_MOUSE_UP => {
                desktop.dragging = None;
            }
            EV_KEY_DOWN => {
                handle_key(
                    &mut desktop,
                    &mut fb,
                    &mut theme,
                    &mut appearance,
                    event.ch as u8,
                );
                redraw = true;
            }
            _ => {}
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("PixelwateDE 1.0 'Rocket'");
        return;
    }
    if let Err(error) = run_desktop() {
        eprintln!("PixelwateDE: {}", error);
        std::process::exit(1);
    }
}
