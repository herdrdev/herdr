use ratatui::layout::Rect;

pub(crate) const ONBOARDING_TITLE: &str = "  herdr";
pub(crate) const ONBOARDING_HELP_LABEL: &str = "?";

pub(crate) fn onboarding_subtitle() -> &'static str {
    crate::i18n::translate("msg.onboarding_subtitle")
}

pub(crate) fn onboarding_description() -> [&'static str; 3] {
    [
        crate::i18n::translate("msg.onboarding_description_mouse"),
        crate::i18n::translate("msg.onboarding_description_sidebar"),
        crate::i18n::translate("msg.onboarding_description_borders"),
    ]
}

pub(crate) fn onboarding_prefix_suffix() -> &'static str {
    crate::i18n::translate("msg.onboarding_prefix_suffix")
}

pub(crate) fn onboarding_help_suffix() -> &'static str {
    crate::i18n::translate("msg.onboarding_help_suffix")
}

pub(crate) fn onboarding_next() -> &'static str {
    crate::i18n::translate("msg.onboarding_next")
}

pub(crate) fn onboarding_welcome_continue_rect(area: Rect) -> Rect {
    super::widgets::continue_button_rect(area)
}
