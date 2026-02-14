use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::model::stage::StageStatus;

/// Stage indicator symbols
const STAGE_DONE: &str = "●";
const STAGE_WIP: &str = "◉";
const STAGE_NOT_STARTED: &str = "○";

/// Colors
const COLOR_DONE: Color = Color::Green;
const COLOR_WIP: Color = Color::Yellow;
const COLOR_NOT_STARTED: Color = Color::DarkGray;
const COLOR_ISSUE_OPEN: Color = Color::White;
const COLOR_ISSUE_CLOSED: Color = Color::DarkGray;
pub const COLOR_SELECTED: Color = Color::Rgb(50, 50, 80);

pub fn stage_span(status: StageStatus) -> Span<'static> {
    match status {
        StageStatus::Done => Span::styled(STAGE_DONE, Style::default().fg(COLOR_DONE)),
        StageStatus::InProgress => Span::styled(STAGE_WIP, Style::default().fg(COLOR_WIP)),
        StageStatus::NotStarted => {
            Span::styled(STAGE_NOT_STARTED, Style::default().fg(COLOR_NOT_STARTED))
        }
    }
}

pub fn issue_number_style(closed: bool) -> Style {
    if closed {
        Style::default().fg(COLOR_ISSUE_CLOSED)
    } else {
        Style::default().fg(COLOR_ISSUE_OPEN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_done_is_green_filled() {
        let span = stage_span(StageStatus::Done);
        assert_eq!(span.content.as_ref(), "●");
        assert_eq!(span.style.fg, Some(Color::Green));
    }

    #[test]
    fn stage_wip_is_yellow_ring() {
        let span = stage_span(StageStatus::InProgress);
        assert_eq!(span.content.as_ref(), "◉");
        assert_eq!(span.style.fg, Some(Color::Yellow));
    }

    #[test]
    fn stage_not_started_is_gray_empty() {
        let span = stage_span(StageStatus::NotStarted);
        assert_eq!(span.content.as_ref(), "○");
        assert_eq!(span.style.fg, Some(Color::DarkGray));
    }
}
