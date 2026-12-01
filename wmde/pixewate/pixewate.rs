// SPDX-License-Identifier: MIT

use std::collections::VecDeque;
use std::ffi::{c_char, c_int, CString};
use std::fs;
use std::io::Read;
use std::os::raw::c_long;
use std::path::{Path, PathBuf};
use std::process::Command;

mod model;

const HEADER_H: i32 = 8;
const TASKBAR_H: i32 = 36;
const TITLEBAR_H: i32 = 26;
const MENU_ROW_H: i32 = 23;
const WINDOW_MARGIN: i32 = 8;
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
    fn hal_console_vt_event() -> c_int;
    fn hal_console_vt_ack(acquired: c_int) -> c_int;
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
        label: "System Settings",
        glyph: "SETUP",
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
        let moved_cursor = self.output.last().and_then(|line| {
            model::terminal_cursor_after_csi(line, self.cursor_column, &self.escape_sequence)
        });
        if let Some(column) = moved_cursor {
            self.cursor_column = column;
            self.escape_sequence.clear();
            return;
        }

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
    Welcome {
        scroll: usize,
    },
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

#[derive(Clone, Copy)]
struct IconContextMenu {
    icon: usize,
    x: i32,
    y: i32,
    hover: Option<usize>,
}

struct Desktop {
    windows: Vec<Window>,
    next_id: usize,
    focused: Option<usize>,
    workspace: usize,
    start_open: bool,
    hover_menu: Option<usize>,
    hover_icon: Option<usize>,
    context_menu: Option<IconContextMenu>,
    calendar_open: bool,
    notifications_open: bool,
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

fn screen_size(fb: &Framebuffer) -> (i32, i32) {
    (fb.width as i32, fb.height as i32)
}

fn place_window(fb: &Framebuffer, w: i32, h: i32) -> (i32, i32) {
    let (screen_w, screen_h) = screen_size(fb);
    let centered_x = (screen_w - w) / 2;
    let x = if screen_w >= 640 {
        centered_x.max(112.min(screen_w - w - 24))
    } else {
        centered_x
    };
    let y = HEADER_H + (screen_h - HEADER_H - TASKBAR_H - h) / 2;
    model::clamp_window_position(x, y, w, h, screen_w, screen_h, HEADER_H + 4, TASKBAR_H)
}

fn new_window_size(fb: &Framebuffer, desired_w: i32, desired_h: i32) -> (i32, i32) {
    let (screen_w, screen_h) = screen_size(fb);
    model::fit_window_size(
        desired_w,
        desired_h,
        screen_w,
        screen_h,
        HEADER_H + 4,
        TASKBAR_H,
        WINDOW_MARGIN,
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
            context_menu: None,
            calendar_open: false,
            notifications_open: false,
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
                matches!(&window.kind, WindowKind::Welcome { .. })
                    && window.workspace == self.workspace
            })
            .map(|window| window.id)
        {
            if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
                window.minimized = false;
            }
            self.raise(id);
            return;
        }
        self.add_window(
            fb,
            "Welcome to PixelwateDE",
            640,
            440,
            WindowKind::Welcome { scroll: 0 },
        );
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
        let (available_w, available_h) = new_window_size(fb, 680, 430);
        let width = if available_w < 680 {
            (available_w * 85 / 100).max(200)
        } else {
            available_w
        };
        let height = if available_h < 430 {
            (available_h * 85 / 100).max(128)
        } else {
            available_h
        };
        let columns = ((width - 28) / 8).clamp(20, 160);
        let rows = ((height - TITLEBAR_H - 16) / 16).clamp(5, 64);
        self.add_window(
            fb,
            "Terminal",
            width,
            height,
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
        self.context_menu = None;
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

fn icon_position(index: usize, width: i32, height: i32) -> (i32, i32) {
    model::desktop_icon_position(index, width, height, HEADER_H, TASKBAR_H)
}

fn draw_pixel_icon(fb: *mut Framebuffer, x: i32, y: i32, index: usize, accent: u32) {
    unsafe {
        match index {
            0 => {
                hal_fill_rect(fb, x + 20, y + 9, 25, 16, 0xC58B4B);
                hal_fill_rect(fb, x + 21, y + 7, 11, 4, 0xE2B66D);
                hal_fill_rect(fb, x + 23, y + 13, 19, 9, accent);
                hal_draw_rect(fb, x + 20, y + 9, 25, 16, DARK);
                hal_fill_rect(fb, x + 27, y + 16, 3, 2, WHITE);
                hal_fill_rect(fb, x + 34, y + 16, 3, 2, WHITE);
            }
            1 => {
                hal_fill_rect(fb, x + 18, y + 8, 14, 18, 0xF5E9C9);
                hal_fill_rect(fb, x + 33, y + 8, 14, 18, 0xFFF4D8);
                hal_draw_rect(fb, x + 18, y + 8, 29, 18, DARK);
                hal_fill_rect(fb, x + 32, y + 9, 2, 16, accent);
                hal_fill_rect(fb, x + 21, y + 12, 8, 2, 0x5888B6);
                hal_fill_rect(fb, x + 21, y + 17, 8, 2, 0x5888B6);
                hal_fill_rect(fb, x + 36, y + 12, 8, 2, 0x5888B6);
                hal_fill_rect(fb, x + 36, y + 17, 8, 2, 0x5888B6);
            }
            2 => {
                hal_fill_rect(fb, x + 17, y + 6, 32, 21, 0xA7B7C7);
                hal_fill_rect(fb, x + 20, y + 9, 26, 15, DARK);
                hal_fill_rect(fb, x + 23, y + 13, 4, 2, 0x72D49A);
                hal_fill_rect(fb, x + 27, y + 15, 2, 2, 0x72D49A);
                hal_fill_rect(fb, x + 29, y + 17, 4, 2, 0x72D49A);
                hal_fill_rect(fb, x + 29, y + 27, 8, 2, 0xA7B7C7);
                hal_fill_rect(fb, x + 25, y + 29, 16, 2, 0xA7B7C7);
            }
            _ => {
                hal_fill_rect(fb, x + 21, y + 5, 23, 24, 0xF5F1E8);
                hal_draw_rect(fb, x + 21, y + 5, 23, 24, DARK);
                hal_fill_rect(fb, x + 25, y + 10, 13, 2, accent);
                hal_fill_rect(fb, x + 25, y + 15, 13, 2, 0x6E9BC0);
                hal_fill_rect(fb, x + 25, y + 20, 10, 2, 0x6E9BC0);
                hal_fill_rect(fb, x + 42, y + 7, 3, 15, 0xE7B84F);
                hal_fill_rect(fb, x + 42, y + 7, 3, 3, 0xD96B58);
                hal_fill_rect(fb, x + 42, y + 20, 3, 3, DARK);
            }
        }
    }
}

fn draw_icon(
    fb: *mut Framebuffer,
    theme: &Theme,
    x: i32,
    y: i32,
    icon: usize,
    label: &str,
    hovered: bool,
    focused: bool,
) {
    let fill = if hovered || focused { MUTED } else { SURFACE };
    unsafe {
        hal_draw_bevel(fb, x + 5, y, 82, 44, true, theme.accent_alt, DARK, fill);
        draw_pixel_icon(fb, x + 14, y + 7, icon, theme.accent);
        let label_color = if focused { WHITE } else { theme.text };
        draw_text(fb, x, y + 50, label, label_color, theme.bg);
        if hovered || focused {
            hal_draw_rect(fb, x + 1, y - 2, 90, 72, theme.accent_alt);
        }
        if focused {
            hal_fill_rect(fb, x + 34, y + 69, 24, 2, theme.accent);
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

fn wrap_guide_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn welcome_guide_lines(max_chars: usize) -> Vec<(String, bool)> {
    let sections = [
        ("ABOUT", true),
        (
            "PixelwateDE is a pixel-style Linux tty1 desktop. Use j/k to scroll this guide; S opens Pixel Menu.",
            false,
        ),
        ("GET STARTED", true),
        (
            "Click a desktop icon or use Pixel Menu to open Pile Manager, Terminal, or Phi Editor. The Welcome button opens your home folder.",
            false,
        ),
        ("DESKTOP BEHAVIOR", true),
        (
            "Drag title bars to move windows; use the title-bar buttons to minimize or close. Switch workspaces with the numbered taskbar buttons.",
            false,
        ),
        (
            "Windows stay within the desktop work area. Terminal uses a shell PTY in its own framed, movable window; Pile Manager previews files.",
            false,
        ),
        ("CONTROLS AND SHORTCUTS", true),
        (
            "S: Pixel Menu   F: Pile Manager   G: Welcome Guide   1-4: switch workspace",
            false,
        ),
        (
            "Use the mouse to launch icons, select menu entries, drag windows, and browse files. Use j/k to scroll this guide.",
            false,
        ),
        (
            "Right-click an app icon for quick actions. Click N for desktop notices or the bottom-right clock for the calendar.",
            false,
        ),
        (
            "In Pile Manager, j/k selects entries, Enter opens, and Backspace goes to the parent folder. In Phi, Ctrl+S saves and Ctrl+Q closes.",
            false,
        ),
        ("SYSTEM REQUIREMENTS", true),
        (
            "Linux framebuffer at /dev/fb0 with read/write access and a readable mouse input device. Start PixelwateDE from tty1.",
            false,
        ),
        ("RELEASE INFORMATION", true),
        ("PixelwateDE 1.0 'Rocket' - Monolithic2ic framebuffer desktop.", false),
    ];
    let mut lines = Vec::new();
    for (text, heading) in sections {
        if heading {
            lines.push((text.to_string(), true));
        } else {
            lines.extend(
                wrap_guide_text(text, max_chars)
                    .into_iter()
                    .map(|line| (line, false)),
            );
        }
    }
    lines
}

fn welcome_guide_top(window: &Window) -> i32 {
    window.y + TITLEBAR_H + if window.h >= 300 { 38 } else { 8 }
}

fn welcome_visible_rows(window: &Window) -> usize {
    welcome_visible_rows_for_height(window.h)
}

fn welcome_visible_rows_for_height(height: i32) -> usize {
    let footer_y = height - 36;
    let guide_top = TITLEBAR_H + if height >= 300 { 38 } else { 8 };
    ((footer_y - guide_top - 8) / 16).max(1) as usize
}

fn draw_welcome(fb: *mut Framebuffer, theme: &Theme, window: &Window, scroll: usize) {
    let compact_banner = window.h >= 300;
    let max_chars = ((window.w - 48) / 8).max(1) as usize;
    let lines = welcome_guide_lines(max_chars);
    let visible_rows = welcome_visible_rows(window);
    let max_scroll = lines.len().saturating_sub(visible_rows);
    let start = scroll.min(max_scroll);
    let top = welcome_guide_top(window);
    let footer_y = window.y + window.h - 36;
    unsafe {
        if compact_banner {
            draw_logo(fb, window.x + 16, window.y + TITLEBAR_H + 7, 96, SURFACE);
            draw_text(
                fb,
                window.x + 122,
                window.y + TITLEBAR_H + 15,
                "WELCOME GUIDE",
                theme.accent_alt,
                SURFACE,
            );
        }

        for (row, (line, heading)) in lines.iter().skip(start).take(visible_rows).enumerate() {
            draw_text(
                fb,
                window.x + 16,
                top + row as i32 * 16,
                line,
                if *heading {
                    theme.accent_alt
                } else {
                    theme.text
                },
                SURFACE,
            );
        }

        let track_h = footer_y - top - 8;
        if lines.len() > visible_rows && track_h > 0 {
            let track_x = window.x + window.w - 10;
            hal_fill_rect(fb, track_x, top, 3, track_h, DARK);
            let thumb_h = (track_h * visible_rows as i32 / lines.len() as i32).max(10);
            let thumb_y = top + (track_h - thumb_h) * start as i32 / max_scroll.max(1) as i32;
            hal_fill_rect(fb, track_x, thumb_y, 3, thumb_h, theme.accent);
        }

        hal_draw_bevel(
            fb,
            window.x + 16,
            footer_y,
            190.min(window.w - 32),
            25,
            true,
            theme.accent_alt,
            DARK,
            theme.accent,
        );
        draw_text(
            fb,
            window.x + 26,
            footer_y + 4,
            "OPEN PILE MANAGER",
            WHITE,
            theme.accent,
        );
        if window.w >= 420 {
            draw_text(
                fb,
                window.x + 218,
                footer_y + 5,
                "J/K scroll  |  S menu",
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
            if line_index == state.cursor_row && visible_cursor {
                let cursor_column = state.cursor_column.min(columns);
                hal_fill_rect(
                    fb,
                    x + 36 + cursor_column as i32 * 8,
                    y,
                    8,
                    16,
                    theme.accent,
                );
            }
            let clipped: String = state.lines[line_index].chars().take(columns).collect();
            draw_text(fb, x + 36, y, &clipped, theme.text, DARK);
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
        WindowKind::Welcome { scroll } => draw_welcome(fb, theme, window, *scroll),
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

const ICON_MENU_WIDTH: i32 = 136;
const ICON_MENU_ROW_H: i32 = 22;

fn icon_context_item_count(icon: usize) -> usize {
    if icon == 2 {
        2
    } else {
        1
    }
}

fn icon_context_menu_height(icon: usize) -> i32 {
    8 + icon_context_item_count(icon) as i32 * ICON_MENU_ROW_H
}

fn icon_context_menu_hit(menu: IconContextMenu, x: i32, y: i32) -> Option<usize> {
    let row = y - menu.y - 4;
    if x < menu.x
        || x >= menu.x + ICON_MENU_WIDTH
        || row < 0
        || row >= icon_context_item_count(menu.icon) as i32 * ICON_MENU_ROW_H
    {
        return None;
    }
    Some((row / ICON_MENU_ROW_H) as usize)
}

unsafe fn draw_icon_context_menu(fb: *mut Framebuffer, theme: &Theme, menu: IconContextMenu) {
    let rows = icon_context_item_count(menu.icon);
    hal_draw_bevel(
        fb,
        menu.x,
        menu.y,
        ICON_MENU_WIDTH,
        icon_context_menu_height(menu.icon),
        true,
        theme.accent_alt,
        DARK,
        SURFACE,
    );
    for row in 0..rows {
        let y = menu.y + 4 + row as i32 * ICON_MENU_ROW_H;
        let fill = if menu.hover == Some(row) {
            MUTED
        } else {
            SURFACE
        };
        if menu.hover == Some(row) {
            hal_fill_rect(
                fb,
                menu.x + 5,
                y,
                ICON_MENU_WIDTH - 10,
                ICON_MENU_ROW_H,
                fill,
            );
        }
        let label = if row == 0 { "Open" } else { "New window" };
        draw_text(fb, menu.x + 12, y + 3, label, theme.text, fill);
    }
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

fn local_date_parts() -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut timestamp: c_long = 0;
        let mut local_time: LocalTime = std::mem::zeroed();
        if time(&mut timestamp) == -1 || localtime_r(&timestamp, &mut local_time).is_null() {
            return None;
        }
        Some((
            local_time.year + 1900,
            local_time.month,
            local_time.month_day,
            local_time.week_day,
        ))
    }
}

fn battery_status() -> Option<String> {
    let supplies = fs::read_dir("/sys/class/power_supply").ok()?;
    for supply in supplies.flatten() {
        let path = supply.path();
        if fs::read_to_string(path.join("type"))
            .ok()
            .map(|value| value.trim() == "Battery")
            .unwrap_or(false)
        {
            let capacity = fs::read_to_string(path.join("capacity"))
                .ok()
                .and_then(|value| value.trim().parse::<u8>().ok())
                .map(|value| format!("B{}%", value))
                .unwrap_or_else(|| String::from("BAT"));
            return Some(capacity);
        }
    }
    None
}

fn month_name(month: i32) -> &'static str {
    match month {
        0 => "January",
        1 => "February",
        2 => "March",
        3 => "April",
        4 => "May",
        5 => "June",
        6 => "July",
        7 => "August",
        8 => "September",
        9 => "October",
        10 => "November",
        _ => "December",
    }
}

fn point_in_popover(x: i32, y: i32, width: i32, taskbar_y: i32, popover_h: i32) -> bool {
    let (left, top, actual_w, actual_h) =
        model::popover_rect(width, taskbar_y, 220, popover_h, HEADER_H);
    x >= left && x < left + actual_w && y >= top && y < top + actual_h
}

unsafe fn draw_calendar_popup(fb: *mut Framebuffer, theme: &Theme, width: i32, taskbar_y: i32) {
    let (x, y, popup_w, popup_h) = model::popover_rect(width, taskbar_y, 220, 202, HEADER_H);
    hal_draw_bevel(
        fb,
        x,
        y,
        popup_w,
        popup_h,
        true,
        theme.accent_alt,
        DARK,
        SURFACE,
    );
    let Some((year, month, day, _)) = local_date_parts() else {
        draw_text(
            fb,
            x + 12,
            y + 12,
            "Calendar unavailable",
            theme.text,
            SURFACE,
        );
        return;
    };
    draw_text(
        fb,
        x + 12,
        y + 10,
        &format!("{} {}", month_name(month), year),
        theme.accent_alt,
        SURFACE,
    );
    let labels = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    let cell_w = ((popup_w - 20) / 7).max(1);
    for (column, label) in labels.iter().enumerate() {
        draw_text(
            fb,
            x + 10 + column as i32 * cell_w,
            y + 36,
            label,
            theme.text,
            SURFACE,
        );
    }
    let first_weekday = model::month_first_weekday(year, month);
    let days = model::month_days(year, month);
    for number in 1..=days {
        let index = first_weekday + number - 1;
        let column = index % 7;
        let row = index / 7;
        let cell_x = x + 8 + column * cell_w;
        let cell_y = y + 58 + row * 20;
        if number == day {
            hal_fill_rect(fb, cell_x - 2, cell_y - 2, cell_w - 1, 18, theme.accent);
        }
        draw_text(
            fb,
            cell_x,
            cell_y,
            &number.to_string(),
            if number == day { WHITE } else { theme.text },
            if number == day { theme.accent } else { SURFACE },
        );
    }
}

unsafe fn draw_notifications_popup(
    fb: *mut Framebuffer,
    theme: &Theme,
    width: i32,
    taskbar_y: i32,
    status: &str,
) {
    let (x, y, popup_w, popup_h) = model::popover_rect(width, taskbar_y, 220, 104, HEADER_H);
    hal_draw_bevel(
        fb,
        x,
        y,
        popup_w,
        popup_h,
        true,
        theme.accent_alt,
        DARK,
        SURFACE,
    );
    draw_text(
        fb,
        x + 12,
        y + 10,
        "Notifications",
        theme.accent_alt,
        SURFACE,
    );
    draw_text(
        fb,
        x + 12,
        y + 34,
        "No new system notifications",
        theme.text,
        SURFACE,
    );
    let status: String = status.chars().take(30).collect();
    draw_text(fb, x + 12, y + 57, &status, theme.text, SURFACE);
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

        let icons = ["Pile Manager", "Welcome", "Terminal", "Phi Editor"];
        let focused_icon = desktop
            .focused
            .and_then(|id| desktop.windows.iter().find(|window| window.id == id))
            .and_then(|window| match &window.kind {
                WindowKind::Pile(_) => Some(0),
                WindowKind::Welcome { .. } => Some(1),
                WindowKind::Terminal(_) => Some(2),
                WindowKind::Phi(_) => Some(3),
                WindowKind::Preview { .. } => None,
            });
        for (index, label) in icons.iter().enumerate() {
            let (icon_x, icon_y) = icon_position(index, width, height);
            draw_icon(
                fb,
                theme,
                icon_x,
                icon_y,
                index,
                label,
                desktop.hover_icon == Some(index),
                focused_icon == Some(index),
            );
        }

        if width >= 520 && height >= 330 {
            let x = width - 224;
            let y = height - TASKBAR_H - 100;
            hal_draw_bevel(fb, x, y, 206, 76, true, theme.accent_alt, DARK, SURFACE);
            hal_fill_rect(fb, x + 8, y + 9, 5, 58, theme.accent);
            draw_text(
                fb,
                x + 24,
                y + 12,
                "DESKTOP STATUS",
                theme.accent_alt,
                SURFACE,
            );
            let status: String = desktop.status.chars().take(25).collect();
            draw_text(fb, x + 24, y + 38, &status, theme.text, SURFACE);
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
        let battery = battery_status();
        let (workspace_x, notifications_x, battery_x, clock_x) =
            model::tray_layout(width, battery.is_some());
        let mut tx = 104;
        for window in desktop
            .windows
            .iter()
            .filter(|window| window.workspace == desktop.workspace)
        {
            if tx + 110 >= workspace_x - 4 {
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

        for workspace in 0..4 {
            let x = workspace_x + workspace as i32 * 22;
            let fill = if desktop.workspace == workspace {
                theme.accent
            } else {
                DARK
            };
            hal_draw_bevel(
                fb,
                x,
                taskbar_y + 4,
                19,
                TASKBAR_H - 8,
                desktop.workspace != workspace,
                theme.accent_alt,
                DARK,
                fill,
            );
            draw_text(
                fb,
                x + 6,
                taskbar_y + 10,
                &(workspace + 1).to_string(),
                WHITE,
                fill,
            );
        }
        hal_draw_bevel(
            fb,
            notifications_x,
            taskbar_y + 4,
            26,
            TASKBAR_H - 8,
            !desktop.notifications_open,
            theme.accent_alt,
            DARK,
            if desktop.notifications_open {
                theme.accent
            } else {
                DARK
            },
        );
        draw_text(
            fb,
            notifications_x + 9,
            taskbar_y + 10,
            "N",
            WHITE,
            if desktop.notifications_open {
                theme.accent
            } else {
                DARK
            },
        );
        if let Some(battery_x) = battery_x {
            let battery_text = battery.as_deref().unwrap_or("BAT");
            hal_draw_bevel(
                fb,
                battery_x,
                taskbar_y + 4,
                42,
                TASKBAR_H - 8,
                false,
                theme.accent_alt,
                DARK,
                DARK,
            );
            draw_text(fb, battery_x + 3, taskbar_y + 10, battery_text, WHITE, DARK);
        }
        hal_draw_bevel(
            fb,
            clock_x,
            taskbar_y + 3,
            54,
            TASKBAR_H - 6,
            !desktop.calendar_open,
            theme.accent_alt,
            DARK,
            if desktop.calendar_open {
                theme.accent
            } else {
                DARK
            },
        );
        draw_text(
            fb,
            clock_x + 5,
            taskbar_y + 5,
            &local_clock(),
            WHITE,
            if desktop.calendar_open {
                theme.accent
            } else {
                DARK
            },
        );
        if let Some((_, month, day, _)) = local_date_parts() {
            draw_text(
                fb,
                clock_x + 5,
                taskbar_y + 19,
                &format!("{:02}/{:02}", day, month + 1),
                theme.text,
                if desktop.calendar_open {
                    theme.accent
                } else {
                    DARK
                },
            );
        }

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

        if let Some(menu) = desktop.context_menu {
            draw_icon_context_menu(fb, theme, menu);
        }
        if desktop.calendar_open {
            draw_calendar_popup(fb, theme, width, taskbar_y);
        } else if desktop.notifications_open {
            draw_notifications_popup(fb, theme, width, taskbar_y, &desktop.status);
        }
    }
}

fn hit_icon(x: i32, y: i32, width: i32, height: i32) -> Option<usize> {
    (0..4).find(|index| {
        let (icon_x, icon_y) = icon_position(*index, width, height);
        x >= icon_x && x < icon_x + 96 && y >= icon_y - 2 && y < icon_y + 70
    })
}

fn icon_action(icon: usize) -> Action {
    match icon {
        0 => Action::PileManager,
        1 => Action::Welcome,
        2 => Action::Terminal,
        _ => Action::PhiEditor,
    }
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
    if ch == b'\x1b' && (desktop.calendar_open || desktop.notifications_open) {
        desktop.calendar_open = false;
        desktop.notifications_open = false;
        return;
    }
    if ch == b'\x1b' && desktop.context_menu.take().is_some() {
        return;
    }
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
            desktop.calendar_open = false;
            desktop.notifications_open = false;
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
                let window_width = window.w;
                let window_height = window.h;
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
                    WindowKind::Welcome { scroll } => {
                        let lines = welcome_guide_lines(((window_width - 48) / 8).max(1) as usize);
                        let visible = welcome_visible_rows_for_height(window_height);
                        let max_scroll = lines.len().saturating_sub(visible);
                        match ch {
                            b'j' => *scroll = (*scroll + 1).min(max_scroll),
                            b'k' => *scroll = scroll.saturating_sub(1),
                            _ => {}
                        }
                    }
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
    let (x, y) = model::clamp_pointer_position(x, y, width, height);
    desktop.cursor = (x, y);
    let taskbar_y = height - TASKBAR_H;

    if desktop.calendar_open && point_in_popover(x, y, width, taskbar_y, 202) {
        return;
    }
    if desktop.notifications_open && point_in_popover(x, y, width, taskbar_y, 104) {
        return;
    }
    let calendar_was_open = desktop.calendar_open;
    let notifications_was_open = desktop.notifications_open;
    desktop.calendar_open = false;
    desktop.notifications_open = false;

    if let Some(menu) = desktop.context_menu {
        let selected = icon_context_menu_hit(menu, x, y);
        desktop.context_menu = None;
        if let Some(item) = selected {
            match (menu.icon, item) {
                (2, 0) => {
                    if let Some(id) = desktop
                        .windows
                        .iter()
                        .rev()
                        .find(|window| {
                            window.workspace == desktop.workspace
                                && matches!(&window.kind, WindowKind::Terminal(_))
                        })
                        .map(|window| window.id)
                    {
                        if let Some(window) =
                            desktop.windows.iter_mut().find(|window| window.id == id)
                        {
                            window.minimized = false;
                        }
                        desktop.raise(id);
                    } else {
                        desktop.open_terminal(fb);
                    }
                }
                (2, 1) => desktop.open_terminal(fb),
                _ => desktop.launch(fb, theme, appearance, icon_action(menu.icon)),
            }
            return;
        }
    }

    if y >= taskbar_y {
        let battery = battery_status();
        let (workspace_x, notifications_x, battery_x, clock_x) =
            model::tray_layout(width, battery.is_some());
        if x >= clock_x && x < width - 4 {
            desktop.calendar_open = !calendar_was_open;
            return;
        }
        if x >= notifications_x && x < clock_x {
            desktop.notifications_open = !notifications_was_open;
            return;
        }
        if let Some(battery_x) = battery_x {
            if x >= battery_x && x < notifications_x {
                return;
            }
        }
        if x >= workspace_x && x < workspace_x + 88 {
            let workspace = ((x - workspace_x) / 22) as usize;
            if workspace < 4 {
                desktop.set_workspace(workspace);
            }
            return;
        }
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
            if task_x + 110 >= workspace_x - 4 {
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
        if let Some(icon) = hit_icon(x, y, width, height) {
            desktop.launch(fb, theme, appearance, icon_action(icon));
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
                    matches!(&window.kind, WindowKind::Welcome { .. }),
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

fn handle_mouse_right_down(desktop: &mut Desktop, fb: &Framebuffer, x: i32, y: i32) {
    let (width, height) = screen_size(fb);
    let (x, y) = model::clamp_pointer_position(x, y, width, height);
    desktop.cursor = (x, y);
    desktop.start_open = false;
    desktop.hover_menu = None;
    desktop.calendar_open = false;
    desktop.notifications_open = false;
    let icon = if window_at(desktop, x, y).is_none() {
        hit_icon(x, y, width, height)
    } else {
        None
    };
    desktop.hover_icon = icon;
    desktop.context_menu = icon.map(|icon| {
        let menu_h = icon_context_menu_height(icon);
        IconContextMenu {
            icon,
            x: x.clamp(0, (width - ICON_MENU_WIDTH).max(0)),
            y: y.clamp(HEADER_H, (height - TASKBAR_H - menu_h).max(HEADER_H)),
            hover: None,
        }
    });
}

fn handle_mouse_move(desktop: &mut Desktop, fb: &mut Framebuffer, x: i32, y: i32) -> bool {
    let (width, height) = screen_size(fb);
    let (x, y) = model::clamp_pointer_position(x, y, width, height);
    desktop.cursor = (x, y);
    let old_icon = desktop.hover_icon;
    let old_menu = desktop.hover_menu;
    let old_context_hover = desktop.context_menu.map(|menu| menu.hover);
    if let Some(menu) = desktop.context_menu.as_mut() {
        menu.hover = icon_context_menu_hit(*menu, x, y);
    }
    desktop.hover_icon = hit_icon(x, y, width, height);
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
    old_icon != desktop.hover_icon
        || old_menu != desktop.hover_menu
        || old_context_hover != desktop.context_menu.map(|menu| menu.hover)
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
    let mut console_active = true;
    loop {
        let vt_event = unsafe { hal_console_vt_event() };
        if vt_event < 0 && console_active {
            unsafe {
                hal_cursor_hide(&mut fb);
                hal_fb_clear(&mut fb, 0x000000);
                hal_fb_flush_dirty(&mut fb);
            }
            if unsafe { hal_console_vt_ack(0) } != 0 {
                return Err(String::from(
                    "Could not release tty1 for a virtual-terminal switch.",
                ));
            }
            console_active = false;
            redraw = false;
        } else if vt_event > 0 && !console_active {
            if unsafe { hal_console_vt_ack(1) } != 0 {
                return Err(String::from(
                    "Could not reacquire tty1 after a virtual-terminal switch.",
                ));
            }
            console_active = true;
            redraw = true;
        }

        if poll_terminal_outputs(&mut desktop) {
            redraw = true;
        }
        if redraw && console_active {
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
        if !console_active {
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
            EV_MOUSE_DOWN if event.buttons & 2 != 0 => {
                handle_mouse_right_down(&mut desktop, &fb, event.x, event.y);
                redraw = true;
            }
            EV_MOUSE_UP => {
                handle_mouse_move(&mut desktop, &mut fb, event.x, event.y);
                desktop.dragging = None;
                redraw = true;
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

#[cfg(test)]
mod tests {
    use super::TerminalState;

    #[test]
    fn terminal_left_right_sequences_preserve_and_redraw_existing_text() {
        let mut terminal = TerminalState {
            master_fd: -1,
            child_pid: -1,
            output: vec![String::from("hello")],
            cursor_column: 5,
            escape_state: 0,
            escape_sequence: Vec::new(),
            pending_input: std::collections::VecDeque::new(),
        };

        terminal.feed_output(b"\x1b[D");
        assert_eq!(terminal.output[0], "hello");
        assert_eq!(terminal.cursor_column, 4);

        terminal.feed_output(b"Xo\x1b[D");
        assert_eq!(terminal.output[0], "hellXo");
        assert_eq!(terminal.cursor_column, 5);

        terminal.feed_output(b"\x1b[C");
        assert_eq!(terminal.output[0], "hellXo");
        assert_eq!(terminal.cursor_column, 6);
    }
}
