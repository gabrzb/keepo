use std::collections::HashMap;
use std::rc::Rc;

use rune::{El, GrowthSpec, ScrollSpec, Tx, col, el, icon, row, text};

use super::{backdrop, bar, empty, entries, phone_search, plain_area};
use crate::core::health::Problem;
use crate::core::model::{Content, Entry, Id, Item, Kind};
use crate::ui::components::{Side, Tone, bracket, button, info_button, key_on_ring, search_field};
use crate::ui::session::Session;
use crate::ui::state::State;
use crate::ui::theme::{self, BODY};
use crate::ui::{format, icons, layout};

/// Narrower than this, the reason of a warning goes on its pin, like on a phone.
const REASONS_BESIDE: f32 = 1100.0;
const FIX_WIDTH: f32 = 112.0;
const IGNORE_WIDTH: f32 = 113.0;
const REASON_WIDTH: f32 = 211.0;

pub fn view(state: &State, session: &Session) -> El {
    let total = session.total(Some(Kind::Password));
    let hint = format::search_hint("nas", Some(Kind::Password), total);
    let search = search_field(Side::Identity, &hint, &state.search);
    let found: Vec<_> = entries::found(session, Some(Kind::Password), &state.search.text, state.settings.order)
        .into_iter()
        .filter(|(id, _)| session.problems.contains_key(*id))
        .map(|(id, entry)| (*id, entry))
        .collect();
    let content = if found.is_empty() {
        plain_area(if state.search.text.is_empty() {
            empty(&icons::SHIELD, theme::pin_note(), "Tudo na linha", [])
        } else {
            empty(&icons::MAGNIFYING_GLASS, theme::pin_setting(), "Nada achado", [])
        })
    } else if layout::compact() {
        let list = col().key("list").w_full().grow(1.0).min_h(0.0).fill(theme::surface_identity());
        let current = found.iter().find(|(id, _)| session.open == Some(*id)).unwrap_or(&found[0]);
        let list = list.scroll(ScrollSpec::default());
        col()
            .grow(1.0)
            .min_h(0.0)
            .child(list.pt(8.0).pb(20.0).child(warnings_on_phone(groups(session, &found), current.0)))
            .child(
                row()
                    .key("warning-actions")
                    .role("toolbar")
                    .h(layout::BOTTOM_BAR)
                    .px(16.0)
                    .gap(8.0)
                    .center_y()
                    .fill(theme::surface_navigation())
                    .child(ignore_button(Tone::QuietOnIdentity, current.0, current.1).h(52.0).grow(1.0))
                    .child(fix_button(Tone::PrimaryOnIdentity, current.0, current.1).h(52.0).grow(1.0)),
            )
    } else {
        let list = col().key("list").w_full().h_full().scroll(ScrollSpec::default());
        backdrop(list.pt(20.0).pb(24.0).child(warnings(groups(session, &found))))
    };
    col()
        .h_full()
        .child(if layout::compact() { phone_search(search) } else { bar(search, [info_button()]) })
        .child(content)
}

type Warned<'a> = (Id, &'a Entry);

/// Entries with the same password, which hang from the same key, and the reason of each warning.
type Group = Vec<(Id, String)>;

fn groups(session: &Session, found: &[Warned]) -> Vec<Group> {
    let owners = owners(session);
    let mut groups: Vec<Group> = Vec::new();
    let mut known: HashMap<&str, usize> = HashMap::new();
    for (id, entry) in found {
        let group = *known.entry(password(entry).unwrap_or_default()).or_insert(groups.len());
        if group == groups.len() {
            groups.push(Vec::new());
        }
        groups[group].push((*id, reason(session, &owners, *id, entry)));
    }
    groups
}

/// An entry of a group that is in sight.
struct Warning<'a> {
    id: Id,
    entry: &'a Entry,
    reason: &'a str,
}

/// Builds only the groups in sight. `row` also takes whether the group is the last one.
fn list(groups: Vec<Group>, height: f32, row: impl Fn(&State, &[Warning], bool) -> El + 'static) -> El {
    let groups = Rc::new(groups);
    let keys = groups.clone();
    col().key("warnings").w_full().growth(GrowthSpec::default()).virtual_rows(
        groups.len(),
        height,
        move |_: &State, i| format!("group-{}", format::hex(&keys[i][0].0)).into(),
        move |state: &State, i| {
            let Some(session) = &state.session else {
                return el();
            };
            let group = groups[i].iter();
            let group: Vec<Warning> =
                group.filter_map(|(id, reason)| Some(Warning { id: *id, entry: session.entry(id)?, reason })).collect();
            if group.is_empty() { el() } else { row(state, &group, i + 1 == groups.len()) }
        },
    )
}

/// The pins of a group at the left, tied to its key.
fn hung(state: &State, group: &[Warning], pins: Vec<El>, look: Hung) -> El {
    let Hung { side, start, end, tall, pitch, reach, key, room } = look;
    let height = pitch * (group.len() - 1) as f32 + tall;
    let teeth = state.teeth(password(group[0].entry).unwrap_or_default());
    let middle = (height - key) / 2.0;
    let left = end + reach - key * 0.2;
    let mut all = el().w_full().h(height).child(bracket(group.len(), pitch, tall, reach).absolute(end, 0.0));
    for (k, pin) in pins.into_iter().enumerate() {
        all = all.child(pin.absolute(start, pitch * k as f32).size(end - start, tall));
    }
    all.child(key_on_ring(side, teeth, key, room - left).absolute(left, middle))
}

struct Hung {
    side: Side,
    /// Where the pins start and end.
    start: f32,
    end: f32,
    tall: f32,
    pitch: f32,
    /// Distance from the pins to the ring of the key.
    reach: f32,
    key: f32,
    /// Where the longest key ends.
    room: f32,
}

fn warnings(groups: Vec<Group>) -> El {
    const TALL: f32 = 56.0;
    const PITCH: f32 = 68.0;
    list(groups, TALL + 24.0, |state, group, last| {
        let width = layout::page_width();
        let beside = width >= REASONS_BESIDE;
        let buttons = width - layout::margin() - FIX_WIDTH - 8.0 - IGNORE_WIDTH;
        let room = buttons - 20.0 - if beside { REASON_WIDTH } else { 0.0 };
        let shared = group.len() > 1;
        let pins = group.iter().map(|Warning { entry, reason, .. }| {
            let under = if beside { format::detail(entry) } else { reason.to_string() };
            pin(entry, &under).label(format!("{}, {reason}", entry.name)).role("group")
        });
        let look = Hung {
            side: Side::Secret,
            start: layout::margin(),
            end: layout::name_width() - 40.0,
            tall: TALL,
            pitch: PITCH,
            reach: if shared { 58.0 } else { 38.0 },
            key: if shared && room - layout::name_width() > 260.0 { 96.0 } else { 60.0 },
            room,
        };
        let mut area = hung(state, group, pins.collect(), look);
        for (row_index, &Warning { id, entry, reason }) in group.iter().enumerate() {
            let line = row()
                .key(format!("warning-{}", format::hex(&id)))
                .absolute(if beside { buttons - REASON_WIDTH } else { buttons }, PITCH * row_index as f32)
                .h(TALL)
                .center_y()
                .children(beside.then(|| {
                    let reason = text(reason.to_string()).font(BODY).color(theme::text_on_secret());
                    el().w(REASON_WIDTH).pr(12.0).child(reason.wrap().max_lines(2)).a11y_hidden()
                }))
                .child(fix_button(Tone::PrimaryOnSecret, id, entry).px(0.0).w(FIX_WIDTH))
                .child(el().w(8.0))
                .child(ignore_button(Tone::QuietOnSecret, id, entry).px(0.0).w(IGNORE_WIDTH));
            area = area.child(line);
        }
        let gap = match (last, shared) {
            (true, _) => 0.0,
            (false, true) => 44.0,
            (false, false) => 24.0,
        };
        col().w_full().pb(gap).child(area)
    })
}

fn warnings_on_phone(groups: Vec<Group>, current: Id) -> El {
    const TALL: f32 = 54.0;
    const GAP: f32 = 16.0;
    list(groups, TALL + GAP, move |state, group, last| {
        let width = layout::page_width();
        let pins = group.iter().map(|&Warning { id, entry, reason }| {
            let mut pin = pin(entry, reason)
                .key(format!("warning-{}", format::hex(&id)))
                .role("button")
                .label(format!("{}, {reason}", entry.name))
                .focusable(true)
                .hover(theme::text_on_identity().alpha(0.18))
                .focus_ring(2.0, 1.0, theme::focus())
                .on_press(move |s: &mut State| {
                    if let Some(session) = &mut s.session {
                        session.open_entry(id, false);
                    }
                });
            if id == current {
                pin = pin.border(2.0, theme::outline());
            }
            pin
        });
        let look = Hung {
            side: Side::Identity,
            start: 16.0,
            end: width - 142.0,
            tall: TALL,
            pitch: 62.0,
            reach: 30.0,
            key: if group.len() > 1 { 60.0 } else { 50.0 },
            room: width - 12.0,
        };
        let gap = if last { 0.0 } else { GAP };
        col().w_full().pb(gap).child(hung(state, group, pins.collect(), look))
    })
}

fn pin(entry: &Entry, under: &str) -> El {
    let ink = theme::text_on_pin();
    let compact = layout::compact();
    row()
        .pl(if compact { 16.0 } else { 20.0 })
        .pr(if compact { 4.0 } else { 10.0 })
        .gap(if compact { 10.0 } else { 12.0 })
        .center_y()
        .corners([28.0, 0.0, 0.0, 28.0])
        .fill(theme::pin_misaligned())
        .child(icon(entries::glyph(Kind::Password), 18.0).color(ink))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(entry.name.clone()).font(BODY).color(ink).truncate())
                .child(text(under.to_string()).font(entries::SMALL).color(ink.alpha(0.85)).truncate())
                .a11y_hidden(),
        )
}

fn fix_button(tone: Tone, id: Id, entry: &Entry) -> El {
    button(tone, "fix", None, "Trocar senha").label(format!("Trocar senha de {}", entry.name)).on_press(
        move |s: &mut State, tx: &mut Tx| {
            s.edit_entry(id, tx);
            s.fill_generated();
            s.tell(
                "Senha nova sorteada. Troque no site antes de salvar aqui; a atual continua no cofre até você salvar.",
            );
        },
    )
}

fn ignore_button(tone: Tone, id: Id, entry: &Entry) -> El {
    button(tone, "ignore", None, "Ignorar aviso").label(format!("Ignorar aviso de {}", entry.name)).on_press(
        move |s: &mut State| {
            let Some(entry) = s.session.as_ref().and_then(|session| session.entry(&id)) else { return };
            let entry = Entry { ignored: true, ..entry.clone() };
            s.apply(vec![(id, Item::Entry(entry))], &[]);
        },
    )
}

/// Who has each password.
type Owners<'a> = HashMap<&'a str, Vec<Warned<'a>>>;

fn owners(session: &Session) -> Owners<'_> {
    let mut owners = Owners::new();
    for (id, entry) in session.entries() {
        if let Some(password) = password(entry) {
            owners.entry(password).or_default().push((*id, entry));
        }
    }
    owners
}

fn reason(session: &Session, owners: &Owners, id: Id, entry: &Entry) -> String {
    let Some(problem) = session.problems.get(&id) else {
        return String::new();
    };
    if *problem != Problem::Repeated {
        return format::problem(*problem);
    }
    let same = password(entry).and_then(|password| owners.get(password)).map_or(&[][..], Vec::as_slice);
    match (same.iter().find(|(other, _)| *other != id), same.len().saturating_sub(2)) {
        (Some((_, twin)), 0) => format!("Repetida em {}", twin.name),
        (Some((_, twin)), more) => format!("Repetida em {} e mais {more}", twin.name),
        (None, _) => "Repetida".into(),
    }
}

fn password(entry: &Entry) -> Option<&str> {
    match &entry.content {
        Content::Password { password, .. } => Some(password),
        _ => None,
    }
}
