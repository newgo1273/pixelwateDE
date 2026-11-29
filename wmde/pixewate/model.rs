// SPDX-License-Identifier: MIT

use std::path::{Component, Path, PathBuf};

pub fn clamp_window_position(
    x: i32,
    y: i32,
    window_w: i32,
    window_h: i32,
    screen_w: i32,
    screen_h: i32,
    top: i32,
    taskbar_h: i32,
) -> (i32, i32) {
    let max_x = (screen_w - window_w).max(0);
    let max_y = (screen_h - taskbar_h - window_h).max(top);
    (x.clamp(0, max_x), y.clamp(top, max_y))
}

pub fn child_path(current: &Path, name: &str) -> Option<PathBuf> {
    if name == ".." {
        return current.parent().map(Path::to_path_buf);
    }

    let mut components = Path::new(name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Some(current.join(name)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{child_path, clamp_window_position};
    use std::path::Path;

    #[test]
    fn keeps_windows_inside_the_visible_desktop() {
        assert_eq!(
            clamp_window_position(900, 700, 400, 250, 800, 640, 40, 36),
            (400, 354)
        );
        assert_eq!(
            clamp_window_position(-10, -5, 1200, 900, 800, 640, 40, 36),
            (0, 40)
        );
    }

    #[test]
    fn resolves_only_a_single_child_or_parent_entry() {
        assert_eq!(
            child_path(Path::new("/home/mn2"), "Documents"),
            Some(Path::new("/home/mn2/Documents").to_path_buf())
        );
        assert_eq!(
            child_path(Path::new("/home/mn2"), ".."),
            Some(Path::new("/home").to_path_buf())
        );
        assert_eq!(child_path(Path::new("/home/mn2"), "../../etc"), None);
        assert_eq!(child_path(Path::new("/home/mn2"), "/etc"), None);
    }
}
