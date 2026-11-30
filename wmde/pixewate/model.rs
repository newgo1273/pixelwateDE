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

fn char_boundary_at_or_before(text: &str, position: usize) -> usize {
    let position = position.min(text.len());
    text.char_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index <= position)
        .last()
        .unwrap_or(0)
}

pub fn insert_editor_char(lines: &mut Vec<String>, row: usize, column: usize, ch: char) -> usize {
    if lines.is_empty() {
        lines.push(String::new());
    }
    let row = row.min(lines.len() - 1);
    let line = &mut lines[row];
    let column = char_boundary_at_or_before(line, column);
    line.insert(column, ch);
    column + ch.len_utf8()
}

pub fn split_editor_line(lines: &mut Vec<String>, row: usize, column: usize) -> (usize, usize) {
    if lines.is_empty() {
        lines.push(String::new());
    }
    let row = row.min(lines.len() - 1);
    let column = char_boundary_at_or_before(&lines[row], column);
    let remainder = lines[row].split_off(column);
    lines.insert(row + 1, remainder);
    (row + 1, 0)
}

pub fn backspace_editor(lines: &mut Vec<String>, row: usize, column: usize) -> (usize, usize) {
    if lines.is_empty() {
        lines.push(String::new());
    }
    let row = row.min(lines.len() - 1);
    let column = char_boundary_at_or_before(&lines[row], column);
    if column > 0 {
        let previous = lines[row][..column]
            .char_indices()
            .last()
            .map(|(index, _)| index)
            .unwrap_or(0);
        lines[row].replace_range(previous..column, "");
        (row, previous)
    } else if row > 0 {
        let previous_column = lines[row - 1].len();
        let current = lines.remove(row);
        lines[row - 1].push_str(&current);
        (row - 1, previous_column)
    } else {
        (row, column)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        backspace_editor, child_path, clamp_window_position, insert_editor_char, split_editor_line,
    };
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

    #[test]
    fn editor_edits_split_and_join_lines_at_utf8_boundaries() {
        let mut lines = vec![String::from("caf\u{e9}")];
        let column = insert_editor_char(&mut lines, 0, 3, '!');
        assert_eq!(lines[0], "caf!\u{e9}");
        assert_eq!(column, 4);

        let (row, column) = split_editor_line(&mut lines, 0, 3);
        assert_eq!(lines, vec![String::from("caf"), String::from("!\u{e9}")]);
        assert_eq!((row, column), (1, 0));

        let (row, column) = backspace_editor(&mut lines, 1, 0);
        assert_eq!(lines, vec![String::from("caf!\u{e9}")]);
        assert_eq!((row, column), (0, 3));
    }
}
