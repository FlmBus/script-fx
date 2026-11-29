//! A block's modal (chain view → click a block): the block, grown. One fixed size for every
//! block (`docs/research/mockups/block-modal.html`): a header (LED, id, type, the sources that
//! move it, close), a display of what the block does on the left, its controls on the right. The
//! display takes the width the controls leave (8: 4 × 2, 300 px; 3: 370 px).
//!
//! The controls are the block's knobs (its params) and its choices (`choice`), in groups of at
//! most eight (`block_groups`); with more than one group, pills above the column switch the page
//! and the display stays. All knobs turn (saved with the project); each route into one is a meta
//! knob on it, in its source's colour. While a source is dragged, every knob takes it (drop = new
//! route). A choice picked rebuilds the graph (saved with the project, like route edits).
//!
//! The shell draws the box, the arrows (‹ › walk the chain) and the transition (`motion`); the
//! title is its own element ([`title`]) so the block's label can grow into it.

use patch::{BlockSpec, Patch, Values};

use super::{block_display, block_groups, chain_view, choice, icons, knob, routing, theme};
use nice_plug_iced::iced::{
    Border, Center, Element, Fill, Padding, Point, Size, Theme,
    widget::{Row, button, column, container, row, space, text},
};

#[derive(Debug, Clone)]
pub enum Message {
    /// Back to the chain (✕, Escape, a click beside the modal).
    Close,
    /// Input on a knob (param index).
    Knob(usize, knob::KnobEvent),
    /// A choice picked.
    Choice(choice::Pick),
    /// Another group of controls (page index).
    Page(usize),
    /// Open the palette of the select at this place on the page, or close it.
    Select(Option<usize>),
}

impl From<choice::Pick> for Message {
    fn from(p: choice::Pick) -> Self {
        Message::Choice(p)
    }
}

impl From<(usize, knob::KnobEvent)> for Message {
    fn from((i, e): (usize, knob::KnobEvent)) -> Self {
        Message::Knob(i, e)
    }
}

/// Every block's modal.
pub const SIZE: Size = Size::new(626.0, 266.0);
const PAD: f32 = 18.0;
/// The header row (as tall as the close button), from the top.
const HEADER_Y: f32 = 15.0;
const HEADER_H: f32 = 26.0;
/// The display and the knobs, from the top.
const BODY_Y: f32 = 58.0;
const BODY_H: f32 = SIZE.height - BODY_Y - PAD;
const GAP: f32 = 16.0;
const CELL_GAP: f32 = 6.0;

/// The title (LED and id): its size, and where it sits in the modal.
pub const TITLE_SIZE: f32 = 16.0;
pub const TITLE_H: f32 = 20.0;
pub const TITLE_AT: Point = Point::new(PAD, HEADER_Y + (HEADER_H - TITLE_H) / 2.0);
const TITLE_LED: f32 = 8.0;

/// Knob columns for `n` knobs: one row up to four, then two rows (at most four columns).
pub fn knob_columns(n: usize) -> usize {
    match n {
        0..=4 => n,
        _ => n.div_ceil(2).min(4),
    }
}

/// The display's width for a block with `n` knobs.
pub fn display_width(n: usize) -> f32 {
    let c = knob_columns(n);
    let inner = SIZE.width - 2.0 * PAD;
    if c == 0 { inner } else { inner - GAP - knobs_width(c) }
}

fn knobs_width(columns: usize) -> f32 {
    columns as f32 * knob::PARAM_SIZE.width + (columns.saturating_sub(1)) as f32 * CELL_GAP
}

/// The modal's content, exactly [`SIZE`] (the shell draws the box behind it). `title`: draw the
/// title (off while the block's label is still growing into it). `page`: the group of controls
/// shown (clamped).
pub fn view<'a>(
    patch: &'a Patch,
    values: &'a Values,
    block: &'a BlockSpec,
    drag: Option<&routing::SourceDrag>,
    title: bool,
    page: usize,
    select: Option<usize>,
) -> Element<'a, Message> {
    let drop = drag.and_then(routing::SourceDrag::param_drop);

    let mut header = Row::new()
        .push(self::title(patch, values, block, if title { 1.0 } else { 0.0 }))
        .push(text(chain_view::type_name(&block.kind)).size(12).color(theme::c().frame_muted));
    // A detector chain: what the detector hears through.
    if let Some(c) = block.kind.detector_chain().filter(|c| !c.0.is_empty()) {
        let ids = c.0.iter().map(|b| b.id.as_str()).collect::<Vec<_>>().join(" · ");
        header = header.push(text(format!("detector ← {ids}")).size(11).color(theme::c().frame_subtle));
    }
    let mut header = header
        .push(space::horizontal().width(Fill))
        .spacing(10)
        .align_y(Center)
        .height(HEADER_H);
    // What moves the block: a chip per source (three, then "+N").
    let sources = chain_view::sources(patch, block);
    for s in sources.iter().take(3) {
        header = header.push(chip(routing::colour(*s), routing::name(patch, *s).to_string()));
    }
    if sources.len() > 3 {
        header = header.push(text(format!("+{}", sources.len() - 3)).size(11).color(theme::c().frame_muted));
    }
    let close = button(container(icons::icon(icons::CLOSE, 10.0, 2.5, theme::c().frame_ink_2)).center(Fill))
        .on_press(Message::Close)
        .width(HEADER_H)
        .height(HEADER_H)
        .padding(0)
        .style(theme::frame_ghost(false));
    header = header.push(close);

    let groups = block_groups::groups(patch, block);
    let page = page.min(groups.len() - 1);
    // Laid out for the fullest page: the display keeps its width while the pages switch.
    let n = block_groups::widest(&groups);
    let display = block_display::display(patch, values, block, Size::new(display_width(n), BODY_H));
    let mut body = Row::new().push(display).spacing(GAP);
    if n > 0 {
        let items = &groups[page].items;
        let cells = items.iter().enumerate().map(move |(pos, item)| cell(patch, values, block, item, pos, drop));
        let width = knobs_width(knob_columns(n));
        // An open select takes the column with its palette until something is picked.
        let open = select.and_then(|pos| items.get(pos).and_then(|item| options(patch, values, block, item)).map(|o| (pos, o)));
        if let Some((_, o)) = open {
            body = body.push(choice::palette(&o.label, &o.options, o.current, Size::new(width, BODY_H), o.on_pick, Message::Select(None)));
        } else {
            let grid = Row::with_children(cells).spacing(CELL_GAP).wrap().vertical_spacing(CELL_GAP);
            body = body.push(container(grid).width(width).height(BODY_H).center_y(BODY_H));
        }
    }
    // Between the header and the body: the pages' pills, over the controls' column.
    let mut pills = Row::new().spacing(4).height(BODY_Y - HEADER_Y - HEADER_H).align_y(Center);
    if groups.len() > 1 {
        pills = pills.push(space::horizontal().width(display_width(n) + GAP));
        for (i, g) in groups.iter().enumerate() {
            pills = pills.push(page_pill(&g.name, i == page).on_press(Message::Page(i)));
        }
    }

    container(column![header, pills, body.height(BODY_H)])
        .width(SIZE.width)
        .height(SIZE.height)
        .padding(Padding { top: HEADER_Y, left: PAD, right: PAD, bottom: PAD })
        .into()
}

/// A control with options (a choice or toggle param, or a setting fixed at build time): what its
/// cell and its palette show, and what a pick sends.
struct Options<'a> {
    label: String,
    options: Vec<String>,
    current: usize,
    on_pick: Box<dyn Fn(usize) -> Message + 'a>,
}

fn options<'a>(patch: &'a Patch, values: &Values, block: &BlockSpec, item: &block_groups::Item) -> Option<Options<'a>> {
    match item {
        block_groups::Item::Param(i) => {
            let (i, spec) = (*i, &patch.params[*i]);
            if spec.control() == patch::Control::Knob {
                return None;
            }
            let current = spec.option(spec.plain(values.base(i))).unwrap_or(0);
            Some(Options {
                label: spec.name.clone(),
                options: spec.options.clone(),
                current,
                on_pick: Box::new(move |k| Message::Knob(i, knob::KnobEvent::Step(spec.option_norm(k)))),
            })
        }
        block_groups::Item::Choice(c) => {
            let current = block.kind.choice(c.name).and_then(|v| c.index_of(&v)).unwrap_or(0);
            let (id, name, values) = (block.id.clone(), c.name, c.options.iter().map(|o| o.0.clone()).collect::<Vec<_>>());
            Some(Options {
                label: c.label.to_string(),
                options: c.options.iter().map(|o| o.1.clone()).collect(),
                current,
                on_pick: Box::new(move |k| Message::Choice(choice::Pick { block: id.clone(), name, value: values[k].clone() })),
            })
        }
        _ => None,
    }
}

/// One control's cell.
fn cell<'a>(patch: &'a Patch, values: &'a Values, block: &'a BlockSpec, item: &block_groups::Item, pos: usize, drop: Option<nice_plug_iced::iced::Color>) -> Element<'a, Message> {
    // A knob on param `i`; `modes` for a timed one.
    let knob_cell = |i: usize, label: &'a str, modes: Option<knob::Modes<'a>>| {
        let spec = &patch.params[i];
        // The knob edits its base value; routes modulate around it (the arc shows where to).
        let v = values.base(i);
        knob::param_cell(knob::Param {
            index: i,
            label,
            value_text: patch.param_text(i, v, values),
            value: v,
            effective: values.params.get(i).copied().unwrap_or(v),
            default: spec.normalize(spec.default_plain()),
            mods: routing::metas(patch, i).1,
            drop,
            modes,
            colours: None,
        })
    };
    if let Some(o) = options(patch, values, block, item) {
        let on_open = (choice::style(&o.options) == choice::Style::Select).then_some(Message::Select(Some(pos)));
        return choice::cell(choice::Cell { label: o.label, options: o.options, current: o.current, on_pick: o.on_pick, on_open, colours: None });
    }
    match item {
        block_groups::Item::Param(i) => knob_cell(*i, &patch.params[*i].name, None),
        // ms | ♪, like Serum's BPM switch: the knob (and whatever moves it) stays; in ♪ it is
        // read as note lengths. The pills flip the block's `synced` switch.
        block_groups::Item::Timed { value, synced } => {
            let (value, synced) = (*value, *synced);
            let on = values.base(synced) > 0.5;
            let unit = if patch.params[value].unit == "Hz" { "Hz" } else { "ms" };
            let modes = knob::Modes { labels: [unit, "♪"], second: on };
            knob_cell(value, &patch.params[value].name, Some(modes)).map(move |m| match m {
                Message::Knob(_, knob::KnobEvent::Mode(sync)) => Message::Knob(synced, knob::KnobEvent::Step(if sync { 1.0 } else { 0.0 })),
                m => m,
            })
        }
        block_groups::Item::Led { label, meter, kind } => {
            let lit = kind.lit(values.blocks.get(*meter).copied().unwrap_or(0.0));
            let colour = match kind {
                block_groups::LedKind::Open => theme::c().led_ok,
                block_groups::LedKind::Reducing => theme::c().led_reduce,
            };
            choice::led(choice::Led { label, lit, colour })
        }
        block_groups::Item::Choice(_) => unreachable!("choices have options"),
    }
}

/// The title: LED and id at [`TITLE_SIZE`], [`TITLE_H`] tall. `alpha` 0 keeps its room
/// but draws nothing.
pub fn title<'a, M: 'a>(patch: &Patch, values: &Values, block: &'a BlockSpec, alpha: f32) -> Element<'a, M> {
    let led = theme::alpha(chain_view::led_colour(patch, values, block), alpha);
    let dot = container(space::horizontal().width(TITLE_LED).height(TITLE_LED)).style(move |_: &Theme| container::Style {
        background: Some(led.into()),
        border: Border { radius: theme::radius(TITLE_LED / 2.0), ..Default::default() },
        ..Default::default()
    });
    let ink = theme::alpha(theme::c().frame_ink, alpha);
    row![dot, text(&block.id).size(TITLE_SIZE).font(theme::font::SANS_SEMIBOLD).color(ink)].spacing(8).align_y(Center).height(TITLE_H).into()
}

/// A page's pill: its group's name, lit when shown.
fn page_pill<'a>(name: &str, on: bool) -> button::Button<'a, Message> {
    button(text(name.to_string()).size(10.5).color(if on { theme::c().frame_ink } else { theme::c().frame_muted }))
        .padding(Padding { top: 1.0, bottom: 1.0, left: 8.0, right: 8.0 })
        .style(move |_: &Theme, status| {
            let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(theme::alpha(theme::c().frame_ink, if on { 0.1 } else if hover { 0.05 } else { 0.0 }).into()),
                border: Border { radius: theme::radius(theme::RADIUS_PILL), ..Default::default() },
                ..Default::default()
            }
        })
}

/// A source that moves the block: its colour and name.
fn chip<'a>(colour: nice_plug_iced::iced::Color, name: String) -> Element<'a, Message> {
    let dot = container(space::horizontal().width(6).height(6)).style(move |_: &Theme| container::Style {
        background: Some(colour.into()),
        border: Border { radius: theme::radius(3.0), ..Default::default() },
        ..Default::default()
    });
    container(row![dot, text(name).size(10.5).color(theme::c().frame_ink_2)].spacing(5).align_y(Center))
        .padding(Padding { top: 3.0, bottom: 3.0, left: 7.0, right: 8.0 })
        .style(|_: &Theme| container::Style {
            background: Some(theme::alpha(theme::c().frame_ink, 0.06).into()),
            border: Border { radius: theme::radius(theme::RADIUS_PILL), ..Default::default() },
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_takes_what_the_knobs_leave() {
        assert_eq!(knob_columns(3), 3);
        assert_eq!(knob_columns(5), 3);
        assert_eq!(knob_columns(8), 4);
        assert_eq!(knob_columns(14), 4);
        assert_eq!(display_width(8), 300.0);
        assert_eq!(display_width(3), 370.0);
        assert_eq!(display_width(0), 590.0);
    }
}
