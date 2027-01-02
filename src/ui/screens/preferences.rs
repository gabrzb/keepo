use rune::{El, ScrollSpec, Tx, col, el, row, text};

use super::setting_line;
use crate::core::settings::{Order, Settings, Start, Theme};
use crate::ui::components::{Side, Tone, button, key_on_ring, segmented, stepper, switch};
use crate::ui::dialog::Dialog;
use crate::ui::session::Session;
use crate::ui::state::State;
use crate::ui::theme::{self, TITLE};
use crate::ui::{format, icons, layout};

pub fn view(state: &State, session: &Session) -> El {
    let security = state.view.security_settings;
    let list =
        col().key(if security { "security-list" } else { "list" }).w_full().h_full().scroll(ScrollSpec::default());
    let tabs = segmented(
        Side::Identity,
        "preferences-tab",
        "Preferências",
        &[(false, "Aplicativo"), (true, "Segurança")],
        security,
        |s, on| s.view.security_settings = on,
    );
    let (left, right) = if security { (access(state, session), locks(state)) } else { (app(state), passwords(state)) };
    if layout::compact() {
        let key = || el().pt(24.0).pb(8.0).child(new_key(state, 84.0, layout::page_width() - 32.0));
        let light = col().w_full().px(16.0).pt(if security { 12.0 } else { 0.0 }).pb(32.0);
        return list
            .child(
                col()
                    .w_full()
                    .px(16.0)
                    .pt(12.0)
                    .pb(20.0)
                    .fill(theme::surface_identity())
                    .child(tabs.w_full())
                    .child(el().h(8.0))
                    .children(left),
            )
            .child(
                light
                    .children((!security).then(key))
                    .children(right)
                    .children((!security).then(|| delete(Side::Secret))),
            );
    }
    const KEY: f32 = 132.0;
    /// Half the ring of the key is on each side.
    const OVER: f32 = 14.0;
    let (width, height) = (layout::page_width(), layout::size().1);
    let half = (width / 2.0).round();
    let title = text("Preferências").font(TITLE).color(theme::text_on_identity());
    let dark = col()
        .w(half)
        .min_h(height)
        .px(24.0)
        .pb(24.0)
        .fill(theme::surface_identity())
        .child(row().h(72.0).center_y().justify_between().child(title).child(tabs))
        .child(el().h(12.0))
        .children(left)
        .child(el().grow(1.0).min_h(24.0))
        .children((!security).then(|| delete(Side::Identity)));
    let first = if security { 84.0 } else { 264.0 };
    let light = col().grow(1.0).min_w(0.0).px(24.0).pt(first).pb(24.0).children(right);
    let key = (!security).then(|| new_key(state, KEY, width - half + OVER - 24.0).absolute(half - OVER, 88.0));
    list.child(el().w_full().child(row().w_full().child(dark).child(light)).children(key))
}

/// The key of a new password, with its size.
fn new_key(state: &State, height: f32, room: f32) -> El {
    let options = state.default_options();
    key_on_ring(Side::Secret, if options.by_words { options.words } else { options.length }, height, room)
}

fn app(state: &State) -> Vec<El> {
    let side = Side::Identity;
    let settings = &state.settings;
    let mut lines = vec![
        setting_line(side, "Tema", true, |label| {
            segmented(
                side,
                "theme",
                label,
                &[
                    (Theme::Contrast, "Contraste"),
                    (Theme::Light, "Claro"),
                    (Theme::Dark, "Escuro"),
                    (Theme::System, "Do sistema"),
                ],
                settings.theme,
                |s, theme| {
                    s.set(|settings| settings.theme = theme);
                },
            )
        }),
        setting_line(side, "Tamanho do texto", false, |label| {
            stepper(side, "text-size", label, &format!("{} px", settings.text_size), |s, by| {
                let sizes = Settings::TEXT_SIZES;
                s.set(|settings| {
                    settings.text_size =
                        settings.text_size.saturating_add_signed(by).clamp(*sizes.start(), *sizes.end())
                });
            })
        }),
        toggle(side, "reduce-motion", "Reduzir movimento", settings.reduce_motion, |s| {
            s.set(|settings| settings.reduce_motion ^= true);
        }),
        setting_line(side, "Ordem das listas", false, |label| {
            segmented(
                side,
                "order",
                label,
                &[(Order::Name, "Nome"), (Order::Recent, "Mais recentes")],
                settings.order,
                |s, order| {
                    s.set(|settings| settings.order = order);
                },
            )
        }),
        setting_line(side, "Ao abrir o cofre, mostrar", true, |label| {
            segmented(
                side,
                "start-page",
                label,
                &[(Start::Home, "Geral"), (Start::Passwords, "Senhas"), (Start::LastPage, "Última página")],
                settings.start,
                |s, start| {
                    s.set(|settings| settings.start = start);
                },
            )
        }),
    ];
    if state.app_folder.is_none() {
        lines.push(toggle(side, "start", "Abrir ao ligar o computador", state.start_on_login, State::toggle_start));
    }
    lines
}

fn passwords(state: &State) -> Vec<El> {
    let side = Side::Secret;
    let options = state.default_options();
    let mut lines = vec![
        setting_line(side, "Tamanho das senhas novas", false, |label| {
            stepper(side, "password-length", label, &format::size(&options), |s, by| {
                s.set_defaults(|options| options.step(by))
            })
        }),
        setting_line(side, "Senhas novas", false, |label| {
            segmented(
                side,
                "by-words",
                label,
                &[(false, "Caracteres"), (true, "Palavras")],
                options.by_words,
                |s, on| s.set_defaults(|options| options.by_words = on),
            )
        }),
    ];
    if !options.by_words {
        lines.push(toggle(side, "new-symbols", "Incluir símbolos", options.symbols, |s| {
            s.set_defaults(|options| options.symbols ^= true);
        }));
        lines.push(toggle(side, "new-lookalikes", "Evitar parecidos (l, 1, I, O, 0)", options.skip_lookalikes, |s| {
            s.set_defaults(|options| options.skip_lookalikes ^= true);
        }));
    }
    let real = state.settings.show_real_length;
    lines.push(toggle(side, "real-length", "Mostrar o tamanho real das senhas", real, |s| {
        s.set(|settings| settings.show_real_length ^= true);
    }));
    lines
}

/// What opens the vault.
fn access(state: &State, session: &Session) -> Vec<El> {
    let side = Side::Identity;
    let settings = &state.settings;
    let tall = |button: El| if layout::compact() { button.h(44.0) } else { button };
    let warn_old = toggle(side, "warn-old", "Avisar senhas com mais de 1 ano", settings.warn_old_passwords, |s| {
        s.set(|settings| settings.warn_old_passwords ^= true);
        if let Some(session) = &mut s.session {
            session.rate(s.settings.warn_old_passwords);
        }
    });
    let change = tall(button(Tone::QuietOnIdentity, "change-password", None, "Trocar"))
        .label("Trocar a senha do cofre")
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.ask(Dialog::ChangePassword);
            tx.focus_when_shown("dialog-password", false);
        });
    // Creating a key file needs a path outside the app, which Android does not give.
    let key_file = (session.has_key_file || state.app_folder.is_none()).then(|| {
        let on = session.has_key_file;
        let label = if on { "Deixar de exigir" } else { "Exigir um arquivo" };
        let change = tall(button(Tone::QuietOnIdentity, "key-file", None, label));
        setting_line(side, "Arquivo-chave", false, |_| {
            change.on_press(move |s: &mut State, tx: &mut Tx| {
                s.ask(if on { Dialog::RemoveKeyFile } else { Dialog::AddKeyFile });
                tx.focus_when_shown("dialog-password", false);
            })
        })
    });
    [setting_line(side, "Senha do cofre", false, |_| change)].into_iter().chain(key_file).chain([warn_old]).collect()
}

/// What locks the vault and hides its passwords.
fn locks(state: &State) -> Vec<El> {
    let side = Side::Secret;
    let settings = &state.settings;
    let minimizing = if state.app_folder.is_some() { "Bloquear ao sair do app" } else { "Bloquear ao minimizar" };
    vec![
        setting_line(side, "Bloquear sem uso", true, |label| {
            segmented(
                side,
                "autolock",
                label,
                &[(Some(1), "1 min"), (Some(5), "5 min"), (Some(30), "30 min"), (None, "Nunca")],
                settings.lock_after_minutes,
                |s, minutes| {
                    s.set(|settings| settings.lock_after_minutes = minutes);
                },
            )
        }),
        toggle(side, "lock-minimized", minimizing, settings.lock_on_minimize, |s| {
            s.set(|settings| settings.lock_on_minimize ^= true);
        }),
        setting_line(side, "Limpar senha copiada", false, |label| {
            segmented(
                side,
                "clear-copy",
                label,
                &[(Some(30), "30 s"), (Some(60), "1 min"), (None, "Nunca")],
                settings.clear_copy_after_seconds,
                |s, seconds| {
                    s.set(|settings| settings.clear_copy_after_seconds = seconds);
                },
            )
        }),
        setting_line(side, "Esconder senha mostrada", false, |label| {
            segmented(
                side,
                "hide-shown",
                label,
                &[(Some(15), "15 s"), (Some(30), "30 s"), (None, "Nunca")],
                settings.hide_shown_after_seconds,
                |s, seconds| {
                    s.set(|settings| settings.hide_shown_after_seconds = seconds);
                },
            )
        }),
    ]
}

fn toggle(side: Side, key: &str, label: &str, on: bool, flip: fn(&mut State)) -> El {
    setting_line(side, label, false, |label| switch(side, key, label, on, move |s, _| flip(s)))
}

fn delete(side: Side) -> El {
    let tone = if side == Side::Identity { Tone::QuietOnIdentity } else { Tone::QuietOnSecret };
    let delete = button(tone, "delete-vault", Some(&icons::TRASH), "Excluir").label("Excluir cofre").on_press(
        |s: &mut State, tx: &mut Tx| {
            s.ask(Dialog::DeleteVault);
            tx.focus_when_shown("dialog-name", false);
        },
    );
    setting_line(side, "Excluir cofre", false, |_| delete).border_sides([0.0; 4], theme::border_on_identity())
}
