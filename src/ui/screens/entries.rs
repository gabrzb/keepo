use std::collections::HashSet;
use std::rc::Rc;

use rune::{Color, Curve, Easing, El, GrowthSpec, Icon, ScrollSpec, Spring, Transition, Tx, col, el, icon, row, text};

use super::opened::open_entry;
use super::{bar, empty, phone_search, plain_area};
use crate::core::model::{Content, Entry, Id, Kind};
use crate::core::settings::Order;
use crate::ui::components::{
    Side, Tone, button, disabled, icon_button, key_link, key_ring, round_button, search_field,
};
use crate::ui::dialog::Dialog;
use crate::ui::session::Session;
use crate::ui::state::{State, line};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons, layout};

const FOLDER_GAP: f32 = 14.0;
/// How far the pin of the open entry goes into the other side.
const REACH: f32 = 36.0;
pub const SMALL: rune::tok::TextStyle = rune::tok::TextStyle::new(13.0, 400.0);
const JOINS: Spring = Spring::new(0.276, 0.34);
const STRETCH: Spring = Spring::new(0.307, 0.12);
const LAST_STAGGERED: usize = 15;

fn header_height() -> f32 {
    if layout::compact() { 44.0 } else { 40.0 }
}

fn row_height() -> f32 {
    if layout::compact() { 50.0 } else { 58.0 }
}

/// Width of the list, where every pin that is in its place ends.
pub fn list_width() -> f32 {
    if layout::compact() { layout::page_width() - 64.0 } else { layout::name_width() }
}

/// Distance from the ring of a folder to the tags of its entries.
fn tag_reach() -> f32 {
    if layout::compact() { 24.0 } else { 28.0 }
}

#[derive(Clone)]
struct Dragged(Id);

#[derive(Clone, Copy)]
struct Hung {
    last: bool,
}

enum Row {
    Folder { id: Option<Id>, name: String, count: usize, warned: usize },
    Entry { id: Id, order: usize, hung: Option<Hung> },
    Gap(usize),
}

pub fn pin_color(kind: Kind) -> Color {
    match kind {
        Kind::Password => theme::pin_password(),
        Kind::Note => theme::pin_note(),
        Kind::Wifi => theme::pin_wifi(),
    }
}

pub fn mark_color(kind: Kind) -> Color {
    match kind {
        Kind::Password => theme::mark_password(),
        Kind::Note => theme::mark_note(),
        Kind::Wifi => theme::mark_wifi(),
    }
}

pub fn glyph(kind: Kind) -> &'static Icon {
    match kind {
        Kind::Password => &icons::KEY,
        Kind::Note => &icons::NOTE,
        Kind::Wifi => &icons::WIFI_HIGH,
    }
}

pub fn new_button(kind: Option<Kind>) -> El {
    let label = match kind {
        None => "Novo registro",
        Some(Kind::Password) => "Nova senha",
        Some(Kind::Note) => "Nova nota",
        Some(Kind::Wifi) => "Nova rede",
    };
    let button = if layout::compact() {
        round_button("new", &icons::PLUS, label)
    } else {
        button(Tone::PrimaryOnSecret, "new", Some(&icons::PLUS), label).help("Ctrl+N")
    };
    button.on_press(move |s: &mut State, tx: &mut Tx| s.new_entry(kind.unwrap_or(Kind::Password), None, tx))
}

/// Notes are searched inside their text; passwords are never matched against a search.
fn matches(entry: &Entry, query: &str) -> bool {
    let fields: Vec<&str> = match &entry.content {
        Content::Password { username, site, .. } => vec![&entry.name, username, site],
        Content::Wifi { security, notes, .. } => vec![&entry.name, security, notes],
        Content::Note { text } => vec![&entry.name, text],
    };
    fields.iter().any(|field| format::fold(field).contains(query))
}

pub fn found<'a>(session: &'a Session, kind: Option<Kind>, search: &str, order: Order) -> Vec<(&'a Id, &'a Entry)> {
    let query = format::fold(search.trim());
    let mut entries: Vec<_> = session
        .entries()
        .filter(|(_, entry)| kind.is_none_or(|kind| entry.content.kind() == kind))
        .filter(|(_, entry)| query.is_empty() || matches(entry, &query))
        .collect();
    entries.sort_by_cached_key(|(id, entry)| {
        let newest = if order == Order::Recent { -entry.updated } else { 0 };
        (newest, format::fold(&entry.name), **id)
    });
    entries
}

pub fn view(state: &State, session: &Session, kind: Option<Kind>) -> El {
    let total = session.total(kind);
    let within = match kind {
        None => "nos",
        Some(Kind::Note) => "no texto das",
        Some(_) => "nas",
    };
    let hint = format::search_hint(within, kind, total);
    let search = search_field(Side::Identity, &hint, &state.search);
    let selecting = session.selected.is_some();
    let frame = |actions: Vec<El>, content: El| {
        if !layout::compact() {
            return col().h_full().child(bar(search, actions)).child(content);
        }
        let mut below =
            row().key("bar").role("toolbar").h(layout::BOTTOM_BAR).px(16.0).gap(8.0).center_y().justify_end();
        below = below.fill(theme::surface_navigation());
        let below = below.children(actions.into_iter().map(|action| action.h(48.0).px(8.0).grow(1.0)));
        col()
            .h_full()
            .child(phone_search(search))
            .child(content.grow(1.0).min_h(0.0))
            .child(below.children((!selecting).then(|| new_button(kind))))
    };
    if total == 0 && kind.is_none_or(|kind| session.folders(kind).next().is_none()) {
        return frame(kind.map(new_folder).into_iter().collect(), plain_area(nothing_yet(state, kind)));
    }
    let entries = found(session, kind, &state.search.text, state.settings.order);
    if entries.is_empty() && !state.search.text.is_empty() {
        let clear =
            button(Tone::QuietOnSecret, "clear", None, "Limpar busca").on_press(|s: &mut State| s.search = line());
        let nothing = empty(&icons::MAGNIFYING_GLASS, theme::pin_setting(), "Nada achado", [clear]);
        return frame(toolbar(state, session, kind), plain_area(nothing));
    }
    let open = session.open.and_then(|id| Some((id, session.entry(&id)?)));
    let rows = match kind {
        Some(kind) if state.search.text.is_empty() => by_folder(session, kind, &entries),
        _ => plain(&entries),
    };
    let dark = el().absolute(0.0, 0.0).w(list_width()).h_full().fill(theme::surface_identity());
    let area = el().key("list-area").grow(1.0).min_h(0.0).child(dark);
    if layout::compact() {
        return match open {
            Some((id, entry)) => open_entry(state, session, id, entry),
            None => frame(toolbar(state, session, kind), area.child(list(rows))),
        };
    }
    let beside = match open {
        Some((id, entry)) => open_entry(state, session, id, entry),
        None => el(),
    };
    let (width, height) = (layout::page_width(), layout::size().1 - 72.0);
    let beside = el().absolute(list_width(), 0.0).size(width - list_width(), height).child(beside);
    let list = el().absolute(0.0, 0.0).size(list_width() + REACH, height).child(list(rows));
    frame(toolbar(state, session, kind), area.child(beside).child(list))
}

/// The actions of a list are in a dark bar on a phone.
fn quiet() -> Tone {
    if layout::compact() { Tone::QuietOnIdentity } else { Tone::QuietOnSecret }
}

fn import_button(tone: Tone, state: &State) -> El {
    let import = button(tone, "import", None, if state.busy { "Lendo" } else { "Importar CSV" });
    if state.busy { disabled(import) } else { import.on_press(|s: &mut State, tx: &mut Tx| s.choose_csv(tx)) }
}

fn toolbar(state: &State, session: &Session, kind: Option<Kind>) -> Vec<El> {
    let Some(kind) = kind else {
        let mut all = vec![import_button(quiet(), state)];
        all.extend((!layout::compact()).then(|| new_button(None)));
        return all;
    };
    if let Some(selected) = &session.selected {
        let count = format::count(selected.len(), "selecionado", "selecionados");
        let muted = if layout::compact() { theme::text_on_identity_muted() } else { theme::text_on_secret_muted() };
        let label = row().center_y().child(text(count).font(BODY).color(muted));
        let done = button(quiet(), "organize-done", None, "Concluir").on_press(|s: &mut State| {
            if let Some(session) = &mut s.session {
                session.selected = None;
            }
        });
        let mut all = vec![label];
        if !selected.is_empty() {
            all.push(
                button(
                    if layout::compact() { Tone::PrimaryOnIdentity } else { Tone::PrimaryOnSecret },
                    "move",
                    None,
                    "Mover para",
                )
                .on_press(move |s: &mut State| s.ask(Dialog::MoveTo(kind))),
            );
        }
        all.push(done);
        return all;
    }
    let organize = button(quiet(), "organize", Some(&icons::CHECK_CIRCLE), "Organizar").on_press(|s: &mut State| {
        if let Some(session) = &mut s.session {
            session.close_entry();
            session.selected = Some(HashSet::new());
        }
    });
    let mut all = vec![organize, new_folder(kind)];
    all.extend((!layout::compact()).then(|| new_button(Some(kind))));
    all
}

fn new_folder(kind: Kind) -> El {
    button(quiet(), "new-folder", Some(&icons::FOLDER_PLUS), "Nova pasta").on_press(
        move |s: &mut State, tx: &mut Tx| {
            s.ask(Dialog::NewFolder(kind));
            tx.focus_when_shown("dialog-name", false);
        },
    )
}

fn nothing_yet(state: &State, kind: Option<Kind>) -> El {
    let title = match kind {
        None => "Cofre vazio",
        Some(Kind::Password) => "Nenhuma senha",
        Some(Kind::Note) => "Nenhuma nota",
        Some(Kind::Wifi) => "Nenhuma rede",
    };
    let mut buttons: Vec<El> = (!layout::compact()).then(|| new_button(kind)).into_iter().collect();
    if matches!(kind, None | Some(Kind::Password)) {
        buttons.push(import_button(Tone::QuietOnSecret, state));
    }
    let (glyph, color) = kind.map_or((&icons::ROWS, theme::pin_setting()), |kind| (glyph(kind), pin_color(kind)));
    empty(glyph, color, title, buttons)
}

fn plain(entries: &[(&Id, &Entry)]) -> Vec<Row> {
    entries.iter().enumerate().map(|(order, (id, _))| Row::Entry { id: **id, order, hung: None }).collect()
}

fn by_folder(session: &Session, kind: Kind, entries: &[(&Id, &Entry)]) -> Vec<Row> {
    let mut folders = session.folder_choices(kind);
    if folders.is_empty() {
        return plain(entries);
    }
    let known: HashSet<Id> = folders.iter().filter_map(|(id, _)| *id).collect();
    folders.push((None, format::NO_FOLDER.into()));
    let mut rows = Vec::new();
    for (index, (id, name)) in folders.into_iter().enumerate() {
        let inside: Vec<Id> = entries
            .iter()
            .filter(|(_, entry)| entry.folder.filter(|folder| known.contains(folder)) == id)
            .map(|(id, _)| **id)
            .collect();
        let count = inside.len();
        let warned = inside.iter().filter(|id| session.problems.contains_key(*id)).count();
        rows.push(Row::Folder { id, name, count, warned });
        if !session.collapsed.contains(&id) {
            rows.extend(inside.into_iter().enumerate().map(|(order, id)| Row::Entry {
                id,
                order,
                hung: Some(Hung { last: order + 1 == count }),
            }));
        }
        rows.push(Row::Gap(index));
    }
    rows
}

fn list(rows: Vec<Row>) -> El {
    let foldered = matches!(rows.first(), Some(Row::Folder { .. }));
    let rows = Rc::new(rows);
    let keys = rows.clone();
    let rows = col()
        .key("rows")
        .role("list")
        .w_full()
        .growth(GrowthSpec { spring: STRETCH, ..GrowthSpec::default() })
        .virtual_rows(
            rows.len(),
            row_height(),
            move |_: &State, i| {
                match &keys[i] {
                    Row::Folder { id, .. } => format!("folder-{}", format::folder_key(*id)),
                    Row::Entry { id, .. } => format!("entry-{}", format::hex(id)),
                    Row::Gap(index) => format!("gap-{index}"),
                }
                .into()
            },
            move |state: &State, i| {
                let Some(session) = &state.session else {
                    return el();
                };
                match &rows[i] {
                    Row::Folder { id, name, count, warned } => folder(session, *id, name, *count, *warned),
                    Row::Entry { id, order, hung } => match session.entry(id) {
                        Some(entry) => entry_row(state, session, *id, entry, *order, *hung),
                        None => el(),
                    },
                    Row::Gap(_) => el().h(FOLDER_GAP),
                }
            },
        );
    col()
        .key("list")
        .w_full()
        .h_full()
        .pt(if foldered { 12.0 } else { 9.0 })
        .pb(24.0)
        .scroll(ScrollSpec::default())
        .child(rows)
}

fn folder(session: &Session, id: Option<Id>, name: &str, count: usize, warned: usize) -> El {
    let closed = session.collapsed.contains(&id);
    if session.stretched == Some(id) {
        session.drawn_flat.set(true);
    }
    let toggle = move |s: &mut State, tx: &mut Tx| {
        let Some(session) = &mut s.session else {
            return;
        };
        if session.collapsed.remove(&id) {
            session.stretched = Some(id);
            session.drawn_flat.set(false);
            tx.request_poll();
        } else {
            session.collapsed.insert(id);
        }
    };
    let muted = theme::text_on_identity_muted();
    let warning = (closed && warned > 0).then(|| format::count(warned, "aviso", "avisos"));
    let mut label = format!("{} {name}, {count}", if closed { "Abrir" } else { "Fechar" });
    if let Some(warning) = &warning {
        label = format!("{label}, {warning}");
    }
    let header = row()
        .key("folder-toggle")
        .role("button")
        .label(label)
        .expanded(!closed)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h(header_height())
        .px(if layout::compact() { 8.0 } else { 4.0 })
        .gap(if layout::compact() { 8.0 } else { 12.0 })
        .center_y()
        .radius(theme::RADIUS_CONTROL)
        .hover(theme::text_on_identity().alpha(0.06))
        .focus_ring(2.0, 0.0, theme::focus())
        .on_press(toggle)
        .child(text(name).font(TITLE).color(theme::text_on_identity()).truncate().a11y_hidden())
        .child(text(count.to_string()).font(BODY).color(muted).a11y_hidden())
        .children(warning.map(|warning| text(warning).font(BODY).color(theme::mark_misaligned()).a11y_hidden()))
        .child(el().grow(1.0))
        .child(text(if closed { "Abrir" } else { "Fechar" }).font(BODY).color(muted).a11y_hidden());
    let mut name_row = row()
        .h(header_height())
        .pl(layout::margin())
        .pr(if layout::compact() { 0.0 } else { 9.0 })
        .gap(if layout::compact() { 0.0 } else { 8.0 })
        .center_y()
        .child(key_ring(header_height(), !closed && count > 0))
        .child(header);
    if let Some(id) = id
        && let Some(kind) = session.items.iter().find_map(|(known, item)| match item {
            crate::core::model::Item::Folder { kind, .. } if *known == id => Some(*kind),
            _ => None,
        })
    {
        let old = name.to_string();
        let slim = |button: El| if layout::compact() { button.w(32.0) } else { button };
        name_row = name_row
            .child(slim(icon_button("rename", &icons::PENCIL_SIMPLE, &format!("Renomear {name}"), muted)).on_press(
                move |s: &mut State, tx: &mut Tx| {
                    s.ask(Dialog::RenameFolder(id, kind));
                    s.form.name = rune::TextEdit::new(old.as_str());
                    s.form.name.set_single_line(true);
                    tx.focus_when_shown("dialog-name", false);
                },
            ))
            .child(
                slim(icon_button("remove", &icons::TRASH, &format!("Excluir pasta {name}"), muted))
                    .on_press(move |s: &mut State| s.ask(Dialog::DeleteFolder(id, kind))),
            );
    }
    takes_entries(row().w_full().h(header_height()).child(name_row.w(list_width())), id)
}

fn takes_entries(row: El, folder: Option<Id>) -> El {
    row.on_payload_drop_as::<State, Dragged>(move |s, dragged, _, tx| {
        tx.animated();
        tx.motion(JOINS);
        s.move_entries(&HashSet::from([dragged.0]), folder);
    })
}

fn entry_row(state: &State, session: &Session, id: Id, entry: &Entry, order: usize, hung: Option<Hung>) -> El {
    let in_folder = hung.is_some();
    let kind = entry.content.kind();
    let problem = session.problems.get(&id);
    let is_open = session.open == Some(id);
    let selected = session.selected.as_ref().map(|all| all.contains(&id));
    let folded = in_folder && order <= LAST_STAGGERED && session.stretched == Some(session.shelf(entry));
    let height = if folded { 1.0 } else { row_height() };
    let ink = theme::text_on_pin();
    let left_glyph = match selected {
        Some(true) => &icons::CHECK_CIRCLE,
        Some(false) => &icons::CIRCLE,
        None => glyph(kind),
    };
    let compact = layout::compact();
    let detail = format::detail(entry);
    let warning = problem.map(|problem| format::problem(*problem));
    let mut label = format!("{}, {detail}", entry.name);
    if let Some(warning) = &warning {
        label = format!("{label}, {warning}");
    }
    let tall = row_height() - 6.0;
    let start = layout::margin() + if in_folder { tag_reach() } else { 0.0 };
    let end = list_width()
        + match (is_open, problem.is_some()) {
            (true, _) => REACH,
            (_, true) => {
                if compact {
                    -22.0
                } else {
                    -32.0
                }
            }
            _ => 0.0,
        };
    let copy_left = if compact {
        list_width() + 10.0
    } else if problem.is_some() && !is_open {
        end - 37.0
    } else {
        363.0
    };
    let mut pin = row()
        .key("name-pin")
        .role("button")
        .label(label)
        .focusable(true)
        .size(end - start, tall)
        .pl(18.0)
        .pr(if compact { 12.0 } else { end - copy_left + 6.0 })
        .gap(12.0)
        .center_y()
        .corners([tall / 2.0, 0.0, 0.0, tall / 2.0])
        .fill(if problem.is_some() { theme::pin_misaligned() } else { pin_color(kind) })
        .hover(theme::text_on_identity().alpha(0.18))
        .focus_ring(2.0, 1.0, theme::focus())
        .drag_payload(Dragged(id))
        .drag_preview_label(entry.name.clone())
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.request_poll();
            let Some(session) = &mut s.session else {
                return;
            };
            match &mut session.selected {
                Some(all) => {
                    if !all.remove(&id) {
                        all.insert(id);
                    }
                }
                None if session.open == Some(id) => session.close_entry(),
                None => session.open_entry(id, false),
            }
        })
        .child(icon(left_glyph, 18.0).color(ink))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(entry.name.clone()).font(BODY).color(ink).truncate())
                .children((!compact).then(|| text(detail).font(SMALL).color(ink.alpha(0.78)).truncate()))
                .a11y_hidden(),
        )
        .children(problem.map(|problem| text(format::brief(*problem)).font(SMALL).color(ink).a11y_hidden()));
    if is_open {
        pin = pin.border(2.0, theme::outline());
    }
    if let Some(on) = selected {
        pin = pin.role("checkbox").checked(on);
    }
    let copy = selected.is_none().then(|| {
        let ink = if compact { theme::text_on_secret() } else { ink };
        let button = icon_button("copy", &icons::COPY, &format!("Copiar {}", entry.name), ink)
            .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx));
        button.absolute(copy_left, if compact { 3.0 } else { 13.0 })
    });
    let mut holder = el().absolute(0.0, 0.0).w_full().h(row_height());
    if !state.still.get() {
        let arriving = state.search.content_revision() == line().content_revision();
        let slide = Curve::tween(0.24, Easing::EASE_OUT);
        holder = holder
            .key("pin-holder")
            .transition(Transition::asymmetric(Transition::offset(-list_width(), 0.0), Transition::opacity()))
            .transition_motion(slide, slide)
            .enter_delay(order.min(LAST_STAGGERED) as f32 * 0.03);
        if arriving {
            holder = holder.enter_in_instant();
        }
    }
    holder = holder.child(pin.absolute(start, 3.0));
    let mut row = el().role("listitem").w_full().h(height);
    row = if compact { row.child(holder).children(copy) } else { row.child(holder.children(copy)) };
    if let Some(Hung { last }) = hung {
        row = row.child(key_link(height, tag_reach(), last).absolute(layout::margin(), 0.0));
        return takes_entries(row.animated_height(height, STRETCH).clip_y(), session.shelf(entry));
    }
    row
}
