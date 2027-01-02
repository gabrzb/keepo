mod button;
mod corridor;
mod dial;
mod field;
mod login_lock;
mod logo;
mod padlock;
pub mod pen;
mod pins;
mod ring;
mod rules;
mod safe;
mod sidebar;
mod split;
mod toggles;

pub use button::{Tone, button, eye, icon_button, info_button, round_button, unless};
pub use corridor::{Frame, Place, corridor, places};
pub use dial::{Dial, Scale};
pub use field::{DOTS, field, labeled, search_field};
pub use login_lock::{LoginLock, UNDER_PLACE};
pub use logo::logo;
pub use padlock::{VAULT_SIDE, padlock};
pub use pins::{Pin, VaultLock};
pub use ring::{bracket, key_link, key_on_ring, key_ring};
pub use rules::password_rules;
pub use safe::Safe;
pub use sidebar::{sidebar, title};
pub use split::{name_side, section, split};
pub use toggles::{labeled_switch, segmented, stepper, switch};

use rune::Color;

use crate::ui::theme;

/// The dark half of a page, with the names, or the light one, with the secrets.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Identity,
    Secret,
}

impl Side {
    pub fn ink(self) -> Color {
        self.pick(theme::text_on_identity, theme::text_on_secret)
    }

    pub fn muted(self) -> Color {
        self.pick(theme::text_on_identity_muted, theme::text_on_secret_muted)
    }

    pub fn border(self) -> Color {
        self.pick(theme::border_on_identity, theme::border_on_secret)
    }

    pub fn raised(self) -> Color {
        self.pick(theme::surface_raised_identity, theme::surface_raised_secret)
    }

    pub fn focus(self) -> Color {
        self.pick(theme::focus, theme::focus_on_secret)
    }

    fn pick(self, identity: fn() -> Color, secret: fn() -> Color) -> Color {
        match self {
            Side::Identity => identity(),
            Side::Secret => secret(),
        }
    }
}
