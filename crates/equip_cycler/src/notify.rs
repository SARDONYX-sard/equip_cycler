//! HUD feedback after a hotkey activation.

use ech_core::{
    gear::{Gear, GearSlot},
    i18n::{Text, Texts},
    settings::NotifyStyle,
};
use libskyrim::sdk::ui::notifications;

/// `[L] Iron Sword, [S] Unrelenting Force`
pub fn equipset_text(equipped: &[Gear], texts: &Texts) -> String {
    equipped
        .iter()
        .map(|g| {
            let prefix = match g.slot() {
                GearSlot::Left => texts.get(Text::NotifyLeft),
                GearSlot::Right => texts.get(Text::NotifyRight),
                GearSlot::Ammo => texts.get(Text::NotifyAmmo),
                GearSlot::Shout => texts.get(Text::NotifyShout),
            };
            let name = crate::gear::gear_name(g)
                .filter(|_| g.extra_name.is_empty())
                .unwrap_or_else(|| g.display_name());
            format!("{prefix} {name}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn show(text: &str, style: NotifyStyle) -> bool {
    match style {
        NotifyStyle::Subtitle => notifications::queue_subtitle(text),
        NotifyStyle::Notification => notifications::queue_notification(text),
        NotifyStyle::None => false,
    }
}

pub fn hide_subtitle() {
    notifications::hide_subtitle();
}
