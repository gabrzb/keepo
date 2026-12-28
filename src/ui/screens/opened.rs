//! The entry that is open, beside the list or over it on a phone.

use rune::{Color, El, Icon, ScrollSpec, Tx, col, el, row, text};

use super::entries::{list_width, pin_color};
use super::note;
use crate::core::model::{Content, Entry, Id, Kind};
use crate::core::totp::Totp;
use crate::ui::components::{DOTS, Side, Tone, button, icon_button, key_on_ring};
use crate::ui::dialog::Dialog;
use crate::ui::session::Session;
use crate::ui::state::State;
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{icons, layout};

/// Narrower than this, the name of each line goes over its value.
const STACKED: f32 = 560.0;
pub const VALUE: rune::tok::TextStyle = rune::tok::TextStyle::new(16.0, 400.0);
const DOT_PITCH: f32 = 13.0;

/// The name of an entry, large, with what goes over its right end.
pub fn tag(name: &str, color: Color, width: f32, height: f32, right: f32) -> El {
    let round = height / 2.0;
    // A rounded right end belongs to a tag with no key, where a note shows its length.
    let room = width - height * 0.6 - if right > 0.0 { 110.0 } else { 0.0 };
    let sizes = if height < 90.0 { [theme::HEADLINE, TITLE] } else { [theme::DISPLAY, theme::HEADLINE] };
    let fits = name.chars().count() as f32 * sizes[0].size * 0.48 <= room;
    let font = sizes[usize::from(!fits)];
    row()
        .key("opened-name")
        .size(width, height)
        .pl(height * 0.3)
        .pr(12.0)
        .center_y()
        .corners([round, right, right, round])
        .fill(color)
        .child(text(name).font(font).color(theme::text_on_pin()).wrap().max_lines(2).grow(1.0).min_w(0.0))
}

pub fn opened_width() -> f32 {
    layout::page_width() - if layout::compact() { 32.0 } else { list_width() + 64.0 + 24.0 }
}

/// The page of one entry: its lines, and its buttons at the end.
pub fn opened(head: El, lines: Vec<El>, buttons: Vec<El>, delete: El, main: Option<El>) -> El {
    let page = col().key("opened").w_full().h_full();
    let body = col().w_full().scroll(ScrollSpec::default());
    if layout::compact() {
        let small = |button: El| button.h(48.0).px(4.0).grow(1.0);
        let foot = col()
            .padding(16.0)
            .gap(16.0)
            .child(row().gap(8.0).children(buttons.into_iter().chain([delete]).map(small)))
            .children(main.map(|main| main.h(52.0)));
        let body =
            body.grow(1.0).min_h(0.0).px(16.0).pt(18.0).child(head).child(col().w_full().pt(16.0).children(lines));
        return page.fill(theme::surface_secret()).child(body).child(foot);
    }
    let foot = row().w_full().mt(32.0).gap(8.0).children(buttons).child(el().grow(1.0)).child(delete);
    let body = body.h_full().pl(64.0).pr(24.0).pt(8.0).pb(24.0).child(head);
    page.child(body.child(col().w_full().pt(28.0).children(lines)).child(foot))
}

/// One underlined line of an open entry.
fn detail_line(label: &str, value: El, buttons: Vec<El>) -> El {
    let stacked = opened_width() < STACKED;
    let name = text(label).font(BODY).color(theme::text_on_secret_muted());
    let line = row()
        .key(format!("line-{label}"))
        .w_full()
        .min_h(if stacked { 80.0 } else { 72.0 })
        .pt(8.0)
        .pb(8.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::border_on_secret());
    let line = if stacked {
        line.child(col().grow(1.0).min_w(0.0).gap(4.0).child(name).child(value))
    } else {
        line.child(name.w(152.0)).child(el().grow(1.0).min_w(0.0).child(value))
    };
    line.children(buttons)
}

fn detail_value(content: &str) -> El {
    text(content.to_string()).font(VALUE).color(theme::text_on_secret()).wrap().wrap_anywhere()
}

/// A button with a name, or only its icon where lines are short.
pub fn line_button(tone: Tone, key: &str, glyph: &'static Icon, label: &str, short: &str) -> El {
    if opened_width() >= STACKED {
        return button(tone, key, Some(glyph), short).label(label);
    }
    let side = if layout::compact() { 44.0 } else { theme::CONTROL_HEIGHT };
    icon_button(key, glyph, label, theme::text_on_secret())
        .size(side, side)
        .fill(theme::surface_raised_secret())
        .border(1.0, theme::border_on_secret())
}

pub fn open_entry(state: &State, session: &Session, id: Id, entry: &Entry) -> El {
    let shown = session.shown;
    let (user, site, secret, extra) = match &entry.content {
        Content::Note { text } => return note::open(session, id, entry, text),
        Content::Password { username, site, password, notes, .. } => {
            (("Usuário ou e-mail", username), site.as_str(), password, notes)
        }
        Content::Wifi { security, password, notes } => (("Segurança", security), "", password, notes),
    };
    let width = opened_width();
    let stacked = width < STACKED;
    let (tall, key) = if stacked { (72.0, 84.0) } else { (96.0, 120.0) };
    let color = pin_color(entry.content.kind());
    let head = if secret.is_empty() {
        tag(&entry.name, color, width, tall, tall / 2.0)
    } else {
        let end = (width * if stacked { 0.55 } else { 0.463 }).round();
        let left = end - key * 0.19;
        let drawn = key_on_ring(Side::Secret, state.teeth(secret), key, width - left);
        el().size(width, key)
            .child(tag(&entry.name, color, end, tall, 0.0).absolute(0.0, (key - tall) / 2.0))
            .child(drawn.absolute(left, 0.0))
    };
    let copy = button(Tone::PrimaryOnSecret, "opened-copy", Some(&icons::COPY), "Copiar senha")
        .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx));
    let mut lines = Vec::new();
    if secret.is_empty() {
        lines.push(detail_line(
            "Senha",
            text("Sem senha").font(VALUE).color(theme::text_on_secret_muted()),
            Vec::new(),
        ));
    } else {
        // Out of the accessibility tree, so it only leaves through the copy button.
        let value = if shown {
            detail_value(secret).key("secret").a11y_hidden()
        } else {
            let taken = if layout::compact() {
                52.0
            } else if stacked {
                190.0
            } else {
                420.0
            };
            let dots = "•".repeat(state.teeth(secret).min(((width - taken) / DOT_PITCH) as usize));
            text(dots).font(DOTS.tracking(4.0)).color(theme::text_on_secret()).truncate().a11y_hidden()
        };
        let (glyph, label) = if shown { (&icons::EYE_SLASH, "Esconder") } else { (&icons::EYE, "Mostrar") };
        let show = line_button(Tone::QuietOnSecret, "opened-show", glyph, &format!("{label} senha"), label)
            .on_press(move |s: &mut State, tx: &mut Tx| show(s, id, !shown, tx));
        let mut buttons = vec![show];
        buttons.extend((!layout::compact()).then(|| if stacked { copy.clone().px(12.0) } else { copy.clone() }));
        lines.push(detail_line("Senha", value, buttons));
    }
    lines.extend(entry.content.totp().map(|totp| one_time_code(id, &totp)));
    let (label, value) = user;
    if !value.is_empty() {
        let mut buttons = Vec::new();
        if entry.content.kind() == Kind::Password {
            let username = value.clone();
            buttons.push(
                line_button(Tone::QuietOnSecret, "copy-user", &icons::COPY, "Copiar usuário", "Copiar").on_press(
                    move |s: &mut State, tx: &mut Tx| {
                        tx.copy(username.clone());
                        s.tell("Usuário copiado");
                    },
                ),
            );
        }
        lines.push(detail_line(label, detail_value(value), buttons));
    }
    if !site.is_empty() {
        lines.push(detail_line("Site", detail_value(site), Vec::new()));
    }
    if shown && !extra.is_empty() {
        lines.push(detail_line("Anotações", detail_value(extra), Vec::new()));
    }
    let [edit, delete] = edit_buttons(id);
    let mut buttons = vec![edit];
    if !entry.history.is_empty() {
        let glyph = (!layout::compact()).then_some(&icons::CLOCK);
        buttons.push(
            button(Tone::QuietOnSecret, "opened-history", glyph, "Senhas antigas")
                .on_press(move |s: &mut State| s.ask(Dialog::History(id))),
        );
    }
    opened(head, lines, buttons, delete, (layout::compact() && !secret.is_empty()).then_some(copy))
}

fn one_time_code(id: Id, totp: &Totp) -> El {
    let now = jiff::Timestamp::now().as_second();
    let code = totp.code(now);
    let (left, right) = code.split_at(code.len() / 2);
    let left_time = format!("Troca em {} s", totp.seconds_left(now));
    let value = row()
        .gap(12.0)
        .center_y()
        .child(text(format!("{left} {right}")).font(theme::HEADLINE).color(theme::text_on_secret()))
        .child(text(left_time).font(BODY).color(theme::text_on_secret_muted()).truncate().shrink())
        .a11y_hidden();
    let copy = line_button(Tone::QuietOnSecret, "copy-code", &icons::COPY, "Copiar código 2FA", "Copiar")
        .on_press(move |s: &mut State, tx: &mut Tx| s.copy_code(id, tx));
    el().key("one-time-code").w_full().child(detail_line("Código 2FA", value, vec![copy]))
}

fn show(state: &mut State, id: Id, shown: bool, tx: &mut Tx) {
    tx.request_poll();
    if let Some(session) = &mut state.session {
        session.open_entry(id, shown);
    }
}

pub fn show_button(id: Id, shown: bool, label: &str) -> El {
    button(Tone::QuietOnSecret, "opened-show", Some(if shown { &icons::EYE_SLASH } else { &icons::EYE }), label)
        .on_press(move |s: &mut State, tx: &mut Tx| show(s, id, !shown, tx))
}

pub fn edit_buttons(id: Id) -> [El; 2] {
    [
        button(Tone::QuietOnSecret, "opened-edit", Some(&icons::PENCIL_SIMPLE), "Editar")
            .on_press(move |s: &mut State, tx: &mut Tx| s.edit_entry(id, tx)),
        button(Tone::QuietOnSecret, "opened-delete", Some(&icons::TRASH), "Excluir")
            .on_press(move |s: &mut State| s.ask(Dialog::DeleteEntry(id))),
    ]
}
