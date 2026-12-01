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

pub fn fit_window_size(
    desired_w: i32,
    desired_h: i32,
    screen_w: i32,
    screen_h: i32,
    top: i32,
    taskbar_h: i32,
    margin: i32,
) -> (i32, i32) {
    let margin = margin.max(0);
    let max_w = (screen_w - margin * 2).max(1);
    let max_h = (screen_h - top - taskbar_h - margin).max(1);
    (
        desired_w.clamp(200.min(max_w), max_w),
        desired_h.clamp(128.min(max_h), max_h),
    )
}

pub fn clamp_pointer_position(x: i32, y: i32, screen_w: i32, screen_h: i32) -> (i32, i32) {
    let max_x = (screen_w - 1).max(0);
    let max_y = (screen_h - 1).max(0);
    (x.clamp(0, max_x), y.clamp(0, max_y))
}

pub fn month_days(year: i32, month: i32) -> i32 {
    match month {
        1 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        1 => 28,
        3 | 5 | 8 | 10 => 30,
        _ => 31,
    }
}

pub fn month_first_weekday(year: i32, month: i32) -> i32 {
    let month = month + 1;
    let (year, month) = if month < 3 {
        (year - 1, month + 12)
    } else {
        (year, month)
    };
    let century = year / 100;
    let year_in_century = year % 100;
    (1 + (13 * (month + 1)) / 5
        + year_in_century
        + year_in_century / 4
        + century / 4
        + 5 * century
        + 6)
        % 7
}

pub fn terminal_cursor_after_csi(
    line: &str,
    cursor_column: usize,
    sequence: &[u8],
) -> Option<usize> {
    let (command, parameters) = sequence.split_last()?;
    let parameter = parameters
        .split(|byte| *byte == b';')
        .next()
        .and_then(|value| std::str::from_utf8(value).ok())
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(1);
    match command {
        b'D' => Some(cursor_column.saturating_sub(parameter)),
        b'C' => Some(cursor_column.saturating_add(parameter).min(line.len())),
        b'G' => Some(parameter.saturating_sub(1).min(line.len())),
        _ => None,
    }
}

pub fn tray_layout(width: i32, has_battery: bool) -> (i32, i32, Option<i32>, i32) {
    let clock_x = width - 58;
    let notifications_x = clock_x - 30;
    let battery_x = has_battery.then_some(notifications_x - 44);
    let workspace_x = battery_x.unwrap_or(notifications_x) - 88;
    (workspace_x, notifications_x, battery_x, clock_x)
}

pub fn popover_rect(
    width: i32,
    taskbar_y: i32,
    popover_w: i32,
    popover_h: i32,
    top_margin: i32,
) -> (i32, i32, i32, i32) {
    let actual_w = popover_w.min((width - 8).max(1));
    let actual_h = popover_h.min((taskbar_y - top_margin - 8).max(1));
    (
        (width - actual_w - 4).max(4),
        (taskbar_y - actual_h - 4).max(top_margin + 4),
        actual_w,
        actual_h,
    )
}

pub fn desktop_icon_position(
    index: usize,
    screen_w: i32,
    screen_h: i32,
    header_h: i32,
    taskbar_h: i32,
) -> (i32, i32) {
    if screen_h - header_h - taskbar_h < 334 {
        (
            14 + (index % 2) as i32 * (screen_w / 2),
            header_h + 8 + (index / 2) as i32 * 76,
        )
    } else {
        (14, header_h + 16 + index as i32 * 82)
    }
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
        backspace_editor, child_path, clamp_pointer_position, clamp_window_position,
        desktop_icon_position, fit_window_size, insert_editor_char, month_days,
        month_first_weekday, popover_rect, split_editor_line, terminal_cursor_after_csi,
        tray_layout,
    };
    use std::path::Path;

    #[test]
    fn keeps_windows_inside_the_visible_desktop() {
        assert_eq!(
            clamp_window_position(900, 700, 400, 250, 800, 640, 40, 36),
            (400, 354)
        );
        assert_eq!(
            clamp_window_position(-10, -5, 800, 564, 800, 640, 40, 36),
            (0, 40)
        );
    }

    #[test]
    fn fits_windows_to_low_and_high_resolution_work_areas() {
        assert_eq!(fit_window_size(640, 440, 320, 240, 44, 36, 8), (304, 152));
        assert_eq!(fit_window_size(640, 440, 1920, 1080, 44, 36, 8), (640, 440));
        assert_eq!(
            clamp_window_position(900, 700, 304, 152, 320, 240, 44, 36),
            (16, 52)
        );
    }

    #[test]
    fn clamps_pointer_coordinates_to_the_framebuffer_edges() {
        assert_eq!(clamp_pointer_position(-8, -2, 800, 640), (0, 0));
        assert_eq!(clamp_pointer_position(900, 700, 800, 640), (799, 639));
        assert_eq!(clamp_pointer_position(48, 96, 800, 640), (48, 96));
    }

    #[test]
    fn calendar_handles_leap_years_and_weekday_offsets() {
        assert_eq!(month_days(2024, 1), 29);
        assert_eq!(month_days(1900, 1), 28);
        assert_eq!(month_days(2000, 1), 29);
        assert_eq!(month_first_weekday(2026, 11), 2);
        assert_eq!(month_first_weekday(2024, 1), 4);
    }

    #[test]
    fn terminal_cursor_sequences_move_without_changing_buffer_content() {
        let line = "hello";
        assert_eq!(terminal_cursor_after_csi(line, 5, b"D"), Some(4));
        assert_eq!(terminal_cursor_after_csi(line, 4, b"2D"), Some(2));
        assert_eq!(terminal_cursor_after_csi(line, 2, b"C"), Some(3));
        assert_eq!(terminal_cursor_after_csi(line, 4, b"9C"), Some(5));
        assert_eq!(terminal_cursor_after_csi(line, 4, b"2G"), Some(1));
        assert_eq!(line, "hello");
    }

    #[test]
    fn taskbar_tray_and_popovers_fit_small_screens() {
        let (workspace, notifications, battery, clock) = tray_layout(320, true);
        assert_eq!(battery, Some(188));
        assert_eq!(workspace + 88, battery.unwrap());
        assert!(battery.unwrap() + 42 <= notifications);
        assert_eq!(notifications + 30, clock);
        assert!(clock + 54 <= 320);

        let (x, y, width, height) = popover_rect(320, 204, 220, 202, 8);
        assert_eq!((x, y, width, height), (96, 12, 220, 188));
        assert!(x + width <= 320);
        assert!(y + height < 204);
    }

    #[test]
    fn places_all_desktop_icons_inside_short_and_tall_work_areas() {
        for (screen_w, screen_h) in [(320, 240), (800, 640)] {
            for index in 0..4 {
                let (x, y) = desktop_icon_position(index, screen_w, screen_h, 40, 36);
                assert!(x >= 0 && x + 96 <= screen_w);
                assert!(y >= 40 && y + 72 <= screen_h - 36);
            }
        }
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
