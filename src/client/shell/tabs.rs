use super::*;

const TAB_SCROLL_BUTTON_WIDTH: u16 = 3;
const MIN_TAB_STRIP_WIDTH: u16 =
    MIN_TAB_WIDTH + NEW_TAB_WIDTH + TAB_SCROLL_BUTTON_WIDTH.saturating_mul(2);

pub(crate) fn render_tab_bar(
    buffer: &mut Buffer,
    area: Rect,
    snapshot: &ClientShellSnapshot,
    config: &ClientShellConfig,
    tab_scroll: &mut usize,
    reveal_focused_tab: &mut bool,
    tab_drag_insert_index: Option<usize>,
    hits: &mut ShellHitMap,
) {
    let palette = &config.palette;
    buffer.set_style(area, Style::default().bg(palette.panel_bg));
    let tabs = focused_workspace_tabs(snapshot);
    let desired_widths = tab_desired_widths(&tabs);
    let content = tab_bar_content_area(snapshot, area);
    let mouse_chrome = config.mouse_capture;
    let new_tab_width = if mouse_chrome { NEW_TAB_WIDTH } else { 0 };
    if area.height > 1 {
        render_wrapped_tabs(
            buffer,
            area,
            content,
            &tabs,
            &desired_widths,
            new_tab_width,
            palette,
            hits,
        );
        *tab_scroll = 0;
        *reveal_focused_tab = false;
    } else {
        render_scrolling_tabs(
            buffer,
            area,
            content,
            &tabs,
            &desired_widths,
            mouse_chrome,
            new_tab_width,
            palette,
            tab_scroll,
            reveal_focused_tab,
            hits,
        );
    }
    if mouse_chrome {
        put_text(
            buffer,
            hits.new_tab.x,
            hits.new_tab.y,
            hits.new_tab.width,
            " + ",
            Style::default().fg(palette.overlay1).bg(palette.panel_bg),
        );
    }
    if let Some(insert_index) = tab_drag_insert_index {
        if let Some((indicator_x, indicator_y)) = tab_drop_indicator(hits, &tabs, insert_index) {
            put_text(
                buffer,
                indicator_x.min(content.right().saturating_sub(1)),
                indicator_y,
                1,
                "│",
                Style::default().fg(palette.accent),
            );
        }
    }
    render_tab_bar_status(buffer, area, snapshot, palette);
}

fn focused_workspace_tabs(snapshot: &ClientShellSnapshot) -> Vec<&ClientShellTab> {
    snapshot
        .tabs
        .iter()
        .filter(|tab| Some(tab.workspace_id.as_str()) == snapshot.focused_workspace_id.as_deref())
        .collect()
}

fn tab_desired_widths(tabs: &[&ClientShellTab]) -> Vec<u16> {
    tabs.iter()
        .map(|tab| {
            let label = tab_label(tab);
            display_width(&label).saturating_add(4).max(MIN_TAB_WIDTH)
        })
        .collect()
}

/// Rows the focused workspace's tabs need when wrapped into a tab bar `width` columns wide.
pub(crate) fn wrapped_tab_rows(
    snapshot: &ClientShellSnapshot,
    config: &ClientShellConfig,
    width: u16,
) -> u16 {
    let content = tab_bar_content_area(snapshot, Rect::new(0, 0, width, 1));
    let new_tab_width = if config.mouse_capture {
        NEW_TAB_WIDTH
    } else {
        0
    };
    let widths = tab_desired_widths(&focused_workspace_tabs(snapshot));
    wrap_tab_rows(&widths, new_tab_width, content.width)
        .len()
        .min(u16::MAX as usize) as u16
}

/// Start index of each row when tabs, followed by a `trailing` new-tab button
/// (index `widths.len()`), are packed greedily into rows `available` columns wide.
fn wrap_tab_rows(widths: &[u16], trailing: u16, available: u16) -> Vec<usize> {
    let trailing = (trailing > 0).then_some(trailing);
    let mut starts = vec![0];
    let mut used = 0u32;
    for (index, width) in widths.iter().copied().chain(trailing).enumerate() {
        let width = u32::from(width);
        if used > 0 && used + 1 + width > u32::from(available) {
            starts.push(index);
            used = width;
        } else {
            used += if used > 0 { 1 + width } else { width };
        }
    }
    starts
}

fn tab_style(tab: &ClientShellTab, palette: &Palette) -> Style {
    if tab.focused {
        let base = Style::default()
            .fg(palette.accent_foreground())
            .bg(palette.accent);
        if tab.custom_label {
            base.add_modifier(Modifier::BOLD)
        } else {
            base
        }
    } else if tab.custom_label {
        Style::default().fg(palette.overlay1).bg(palette.surface0)
    } else {
        Style::default().fg(palette.overlay0).bg(palette.surface0)
    }
}

fn draw_tab(buffer: &mut Buffer, rect: Rect, tab: &ClientShellTab, palette: &Palette) {
    let name = tab_label(tab);
    let padding = rect.width.saturating_sub(display_width(&name));
    let left = padding / 2;
    let text = format!(
        "{empty:left$}{name}{empty:right_padding$}",
        empty = "",
        left = left as usize,
        right_padding = padding.saturating_sub(left) as usize,
    );
    put_text(
        buffer,
        rect.x,
        rect.y,
        rect.width,
        &text,
        tab_style(tab, palette),
    );
}

#[allow(clippy::too_many_arguments)] // Mirrors render_scrolling_tabs; both are private render helpers.
fn render_wrapped_tabs(
    buffer: &mut Buffer,
    area: Rect,
    content: Rect,
    tabs: &[&ClientShellTab],
    desired_widths: &[u16],
    new_tab_width: u16,
    palette: &Palette,
    hits: &mut ShellHitMap,
) {
    let starts = wrap_tab_rows(desired_widths, new_tab_width, content.width);
    let row_of = |index: usize| starts.partition_point(|&start| start <= index) - 1;
    let mut x = content.x;
    let mut row = 0;
    for (index, tab) in tabs.iter().enumerate() {
        let tab_row = row_of(index);
        if tab_row != row {
            row = tab_row;
            x = content.x;
        }
        let y = area.y.saturating_add(row as u16);
        if y >= area.bottom() {
            break;
        }
        let width = desired_widths[index].min(content.right().saturating_sub(x));
        if width == 0 {
            continue;
        }
        let rect = Rect::new(x, y, width, 1);
        draw_tab(buffer, rect, tab, palette);
        hits.tabs.push((rect, tab.tab_id.clone()));
        x = x.saturating_add(width + 1);
    }
    if new_tab_width > 0 {
        if row_of(tabs.len()) != row {
            row = row_of(tabs.len());
            x = content.x;
        }
        let y = area
            .y
            .saturating_add(row as u16)
            .min(area.bottom().saturating_sub(1));
        hits.new_tab = Rect::new(
            x.min(content.right()),
            y,
            content.right().saturating_sub(x).min(new_tab_width),
            1,
        );
    }
}

#[allow(clippy::too_many_arguments)] // Private render helper split out of render_tab_bar unchanged.
fn render_scrolling_tabs(
    buffer: &mut Buffer,
    area: Rect,
    content: Rect,
    tabs: &[&ClientShellTab],
    desired_widths: &[u16],
    mouse_chrome: bool,
    new_tab_width: u16,
    palette: &Palette,
    tab_scroll: &mut usize,
    reveal_focused_tab: &mut bool,
    hits: &mut ShellHitMap,
) {
    let desired_total = desired_widths
        .iter()
        .copied()
        .fold(0_u16, u16::saturating_add)
        .saturating_add(tabs.len().saturating_sub(1).min(u16::MAX as usize) as u16)
        .saturating_add(new_tab_width);
    let overflow =
        desired_total > content.width && (!mouse_chrome || content.width >= MIN_TAB_STRIP_WIDTH);
    let available = if overflow && mouse_chrome {
        content
            .width
            .saturating_sub(NEW_TAB_WIDTH)
            .saturating_sub(TAB_SCROLL_BUTTON_WIDTH.saturating_mul(2))
    } else {
        content.width.saturating_sub(new_tab_width)
    };
    let max_scroll = max_tab_scroll(desired_widths, available);
    if !overflow {
        *tab_scroll = 0;
    } else if *reveal_focused_tab {
        if let Some(focused) = tabs.iter().position(|tab| tab.focused) {
            *tab_scroll = centered_tab_scroll(focused, desired_widths, available).min(max_scroll);
        }
    } else {
        *tab_scroll = (*tab_scroll).min(max_scroll);
    }
    *reveal_focused_tab = false;

    let mut x = content.x;
    let tab_right = if overflow && mouse_chrome {
        hits.tab_scroll_left = Rect::new(
            content.x,
            content.y,
            TAB_SCROLL_BUTTON_WIDTH.min(content.width),
            1,
        );
        put_text(
            buffer,
            hits.tab_scroll_left.x,
            content.y,
            hits.tab_scroll_left.width,
            " < ",
            Style::default()
                .fg(if *tab_scroll > 0 {
                    palette.overlay1
                } else {
                    palette.overlay0
                })
                .bg(palette.surface0),
        );
        x = hits.tab_scroll_left.right();
        content
            .right()
            .saturating_sub(NEW_TAB_WIDTH + TAB_SCROLL_BUTTON_WIDTH)
    } else {
        content.right().saturating_sub(new_tab_width)
    };

    let mut first_visible = None;
    let mut last_visible = None;
    for (index, tab) in tabs.iter().enumerate().skip(*tab_scroll) {
        let desired = desired_widths[index];
        let remaining = tab_right.saturating_sub(x);
        let width = desired.min(remaining);
        if width == 0 {
            break;
        }
        let rect = Rect::new(x, area.y, width, 1);
        draw_tab(buffer, rect, tab, palette);
        hits.tabs.push((rect, tab.tab_id.clone()));
        first_visible.get_or_insert(index);
        last_visible = Some(index);
        x = x.saturating_add(width + 1);
        if width < desired {
            break;
        }
    }

    if overflow && mouse_chrome {
        hits.tab_scroll_right = Rect::new(tab_right, area.y, TAB_SCROLL_BUTTON_WIDTH, 1);
        let can_scroll_right = *tab_scroll < max_scroll;
        put_text(
            buffer,
            hits.tab_scroll_right.x,
            area.y,
            hits.tab_scroll_right.width,
            " > ",
            Style::default()
                .fg(if can_scroll_right {
                    palette.overlay1
                } else {
                    palette.overlay0
                })
                .bg(palette.surface0),
        );
        hits.new_tab = Rect::new(
            hits.tab_scroll_right.right(),
            area.y,
            content
                .right()
                .saturating_sub(hits.tab_scroll_right.right())
                .min(NEW_TAB_WIDTH),
            1,
        );
    } else if mouse_chrome {
        hits.new_tab = Rect::new(
            x.min(content.right()),
            area.y,
            content.right().saturating_sub(x).min(NEW_TAB_WIDTH),
            1,
        );
    }

    if first_visible.is_some_and(|index| index > 0) {
        let ellipsis_x = if hits.tab_scroll_left.width > 0 {
            hits.tab_scroll_left.right()
        } else {
            content.x
        };
        put_text(
            buffer,
            ellipsis_x,
            area.y,
            u16::from(ellipsis_x < content.right()),
            "…",
            Style::default().fg(palette.overlay0),
        );
    }
    if last_visible.is_some_and(|index| index + 1 < tabs.len()) {
        let ellipsis_x = if hits.tab_scroll_right.width > 0 {
            hits.tab_scroll_right.x.saturating_sub(1)
        } else {
            content.right().saturating_sub(1)
        };
        put_text(
            buffer,
            ellipsis_x,
            area.y,
            u16::from(ellipsis_x >= content.x && ellipsis_x < content.right()),
            "…",
            Style::default().fg(palette.overlay0),
        );
    }
}

pub(crate) fn tab_bar_status_width(snapshot: &ClientShellSnapshot) -> u16 {
    let content = snapshot.tab_bar_right.iter().fold(0u16, |width, segment| {
        width.saturating_add(display_width(&segment.text))
    });
    let separators = snapshot.tab_bar_right.len().saturating_sub(1);
    content.saturating_add(
        display_width(&snapshot.tab_bar_right_separator)
            .saturating_mul(separators.min(u16::MAX as usize) as u16),
    )
}

fn tab_bar_status_area(snapshot: &ClientShellSnapshot, area: Rect) -> Option<Rect> {
    let width = tab_bar_status_width(snapshot);
    if width == 0 {
        return None;
    }
    let reserved = width.saturating_add(1);
    (area.width.saturating_sub(reserved) >= MIN_TAB_STRIP_WIDTH)
        .then(|| Rect::new(area.right().saturating_sub(width), area.y, width, 1))
}

fn tab_bar_content_area(snapshot: &ClientShellSnapshot, area: Rect) -> Rect {
    let reserved = tab_bar_status_area(snapshot, area)
        .map(|status| status.width.saturating_add(1))
        .unwrap_or(0);
    Rect {
        width: area.width.saturating_sub(reserved),
        ..area
    }
}

fn render_tab_bar_status(
    buffer: &mut Buffer,
    area: Rect,
    snapshot: &ClientShellSnapshot,
    palette: &Palette,
) {
    let Some(status) = tab_bar_status_area(snapshot, area) else {
        return;
    };
    let separator_width = display_width(&snapshot.tab_bar_right_separator);
    let mut x = status.x;
    for (index, segment) in snapshot.tab_bar_right.iter().enumerate() {
        if index > 0 && separator_width > 0 {
            put_text(
                buffer,
                x,
                area.y,
                separator_width,
                &snapshot.tab_bar_right_separator,
                Style::default().fg(palette.overlay0).bg(palette.panel_bg),
            );
            x = x.saturating_add(separator_width);
        }
        let width = display_width(&segment.text);
        let style = if segment.accent {
            Style::default()
                .fg(palette.accent_foreground())
                .bg(palette.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(palette.overlay1).bg(palette.panel_bg)
        };
        put_text(buffer, x, area.y, width, &segment.text, style);
        x = x.saturating_add(width);
    }
}

fn tab_drop_indicator(
    hits: &ShellHitMap,
    tabs: &[&ClientShellTab],
    insert_index: usize,
) -> Option<(u16, u16)> {
    let visible = hits
        .tabs
        .iter()
        .filter_map(|(rect, tab_id)| {
            tabs.iter()
                .position(|tab| tab.tab_id == *tab_id)
                .map(|index| (index, *rect))
        })
        .collect::<Vec<_>>();
    let (first_index, first_rect) = *visible.first()?;
    let (last_index, last_rect) = *visible.last()?;
    let scrolling = hits.tab_scroll_left.width > 0;
    if insert_index == 0 {
        return Some(if first_index == 0 || !scrolling {
            (first_rect.x, first_rect.y)
        } else {
            (hits.tab_scroll_left.right(), hits.tab_scroll_left.y)
        });
    }
    if let Some((_, rect)) = visible.iter().find(|(index, _)| *index == insert_index) {
        return Some((rect.x.saturating_sub(1), rect.y));
    }
    if insert_index >= tabs.len() {
        return Some(if last_index + 1 >= tabs.len() || !scrolling {
            (last_rect.right(), last_rect.y)
        } else {
            (
                hits.tab_scroll_right.x.saturating_sub(1),
                hits.tab_scroll_right.y,
            )
        });
    }
    None
}

fn centered_tab_scroll(focused: usize, widths: &[u16], available: u16) -> usize {
    let mut best = focused;
    let mut best_distance = u16::MAX;
    for start in 0..=focused {
        let before = widths
            .iter()
            .copied()
            .enumerate()
            .skip(start)
            .take(focused.saturating_sub(start))
            .fold(0u16, |width, (_, tab)| width.saturating_add(tab + 1));
        if before >= available {
            continue;
        }
        let focused_width = widths[focused].min(available.saturating_sub(before));
        let center = before.saturating_mul(2).saturating_add(focused_width);
        let distance = center.abs_diff(available);
        if distance <= best_distance {
            best_distance = distance;
            best = start;
        }
    }
    best
}

fn max_tab_scroll(widths: &[u16], available: u16) -> usize {
    let Some((&last, preceding)) = widths.split_last() else {
        return 0;
    };
    let mut start = preceding.len();
    let mut used = u32::from(last);
    // Keep the longest fully visible suffix, not merely a sliver of the last tab.
    // An oversized last tab must still be reachable at the start of the strip.
    for width in preceding.iter().rev() {
        let required = used + 1 + u32::from(*width);
        if required > u32::from(available) {
            break;
        }
        used = required;
        start -= 1;
    }
    start
}

fn tab_label(tab: &ClientShellTab) -> String {
    if tab.zoomed {
        format!("{} Z", tab.label)
    } else {
        tab.label.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{max_tab_scroll, wrap_tab_rows};

    #[test]
    fn wrapping_packs_tabs_greedily_and_keeps_new_tab_button_on_last_row() {
        // (widths, trailing new-tab width, available, expected row starts)
        for (widths, trailing, available, expected) in [
            (&[][..], 3, 20, vec![0]),
            (&[8, 8][..], 3, 21, vec![0]),
            // Button no longer fits beside the tabs and starts its own row.
            (&[8, 8][..], 3, 20, vec![0, 2]),
            (&[8, 8, 8][..], 0, 17, vec![0, 2]),
            (&[8, 8, 8][..], 0, 16, vec![0, 1, 2]),
            // An oversized tab still gets a row of its own instead of looping.
            (&[30, 8][..], 0, 10, vec![0, 1]),
        ] {
            assert_eq!(
                wrap_tab_rows(widths, trailing, available),
                expected,
                "widths={widths:?}, trailing={trailing}, available={available}"
            );
        }
    }

    #[test]
    fn trailing_scroll_limit_accounts_for_full_widths_and_separators() {
        for (widths, available, expected) in [
            (&[][..], 0, 0),
            (&[8, 13][..], 0, 1),
            (&[8, 13][..], 1, 1),
            (&[8, 13][..], 12, 1),
            (&[8, 13][..], 21, 1),
            (&[8, 13][..], 22, 0),
            (&[8, 13][..], 30, 0),
            (&[8, u16::MAX][..], u16::MAX, 1),
        ] {
            assert_eq!(
                max_tab_scroll(widths, available),
                expected,
                "widths={widths:?}, available={available}"
            );
        }
    }
}
