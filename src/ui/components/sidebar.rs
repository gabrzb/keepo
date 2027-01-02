use rune::{Color, El, Icon, ScrollSpec, Spring, col, el, icon, row, text};

use super::{Tone, button, logo};
use crate::core::model::Kind;
use crate::ui::screens::entries::{glyph, mark_color};
use crate::ui::session::Session;
use crate::ui::state::{Page, Screen, State};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons, layout};

const BOLT: Spring = Spring::new(0.28, 0.12);

fn item_height() -> f32 {
    if layout::compact() { 44.0 } else { 40.0 }
}

pub fn title(page: Page) -> &'static str {
    match page {
        Page::Home => "Geral",
        Page::All => "Todos os registros",
        Page::Kind(Kind::Password) => "Senhas",
        Page::Kind(Kind::Note) => "Notas segredo",
        Page::Kind(Kind::Wifi) => "Wifi",
        Page::Generator => "Gerador",
        Page::Backup => "Backup",
        Page::Security => "Segurança",
        Page::Trash => "Lixeira",
        Page::Preferences => "Preferências",
    }
}

/// The pages in the order they show, with a line between the groups.
const MENU: [&[Page]; 3] = [
    &[Page::Home],
    &[Page::All, Page::Kind(Kind::Password), Page::Kind(Kind::Note), Page::Kind(Kind::Wifi)],
    &[Page::Generator, Page::Backup, Page::Security, Page::Trash, Page::Preferences],
];
const HEAD: f32 = 56.0;
const PADDING: f32 = 16.0;
/// Space above and below a line.
const LINE_MARGIN: f32 = 10.0;

fn look(page: Page) -> (&'static Icon, Color) {
    let glyph = match page {
        Page::Home => &icons::HOUSE,
        Page::All => &icons::ROWS,
        Page::Kind(kind) => return (glyph(kind), mark_color(kind)),
        Page::Generator => &icons::DICE_FIVE,
        Page::Backup => &icons::ARCHIVE,
        Page::Security => &icons::SHIELD,
        Page::Trash => &icons::TRASH,
        Page::Preferences => &icons::SLIDERS_HORIZONTAL,
    };
    (glyph, theme::text_on_identity_muted())
}

/// Top of the bolt behind the current page. It has one place for all, so it can slide.
fn bolt_top(page: Page) -> f32 {
    let group = MENU.iter().position(|group| group.contains(&page)).unwrap_or_default();
    let index = MENU.iter().copied().flatten().position(|other| *other == page).unwrap_or_default();
    PADDING + HEAD + index as f32 * item_height() + group as f32 * (LINE_MARGIN * 2.0 + 1.0)
}

pub fn sidebar(state: &State, session: &Session, current: Page) -> El {
    let width = if layout::compact() { 288.0 } else { 240.0 };
    let total = |page| match page {
        Page::All => Some(session.total(None)),
        Page::Kind(kind) => Some(session.total(Some(kind))),
        Page::Security => Some(session.problems.len()).filter(|warnings| *warnings > 0),
        Page::Trash => Some(session.trash().len()).filter(|deleted| *deleted > 0),
        Page::Home | Page::Generator | Page::Backup | Page::Preferences => None,
    };
    let mut all = col()
        .key("sidebar")
        .role("navigation")
        .label("Cofre")
        .w(width)
        .h_full()
        .padding(PADDING)
        .fill(theme::surface_navigation())
        .child(
            el().key("bolt")
                .absolute(PADDING, bolt_top(current))
                .size(width - PADDING * 2.0, item_height())
                .radius(theme::RADIUS_CONTROL)
                .fill(theme::surface_raised_identity())
                .motion(BOLT)
                .a11y_hidden(),
        )
        .child(row().h(HEAD).px(12.0).pb(8.0).center_y().child(logo()));
    for (index, group) in MENU.iter().enumerate() {
        all = all.children((index > 0).then(|| line(&format!("line-{index}"))));
        all = all.children(group.iter().map(|page| entry(*page, *page == current, total(*page))));
    }
    let all = all.child(el().key("space").grow(1.0)).child(
        col()
            .key("open-vault")
            .padding(12.0)
            .gap(12.0)
            .radius(theme::RADIUS_SURFACE)
            .fill(theme::surface_raised_identity())
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text(format::vault_name(&state.path)).font(TITLE).color(theme::text_on_identity()).truncate(),
                    )
                    .child(
                        text(state.place(&state.path))
                            .font(BODY)
                            .color(theme::text_on_identity_muted())
                            .truncate_head(),
                    ),
            )
            .child(
                button(Tone::QuietOnIdentity, "lock", None, "Sair")
                    .help("Bloquear o cofre (Ctrl+L)")
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.go(Screen::Login, tx)),
            ),
    );
    if layout::compact() { all.scroll(ScrollSpec::default()) } else { all }
}

fn line(key: &str) -> El {
    el().key(key)
        .h(1.0)
        .ml(12.0)
        .mr(12.0)
        .mt(LINE_MARGIN)
        .mb(LINE_MARGIN)
        .fill(theme::border_on_identity())
        .a11y_hidden()
}

fn entry(page: Page, current: bool, total: Option<usize>) -> El {
    let (label, (glyph, color)) = (title(page), look(page));
    let ink = if current { theme::text_on_identity() } else { theme::text_on_identity_muted() };
    let color = if current && color == theme::text_on_identity_muted() { ink } else { color };
    let mut item = row()
        .key(format!("page-{label}"))
        .role("link")
        .label(match total {
            Some(total) => format!("{label}, {total}"),
            None => label.into(),
        })
        .focusable(true)
        .h(item_height())
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(theme::RADIUS_CONTROL)
        .focus_ring(2.0, 0.0, theme::focus())
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(Screen::Page(page), tx))
        .child(icon(glyph, 18.0).color(color))
        .child(text(label).font(BODY).color(ink).grow(1.0).a11y_hidden());
    item = if current { item.current(rune::Current::Page) } else { item.hover_fill(theme::surface_hover()) };
    if let Some(total) = total {
        item = item.child(text(total.to_string()).font(BODY).color(theme::text_on_identity_muted()).a11y_hidden());
    }
    item
}
