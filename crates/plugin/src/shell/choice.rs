//! The cells for settings that aren't knobs, at a knob cell's size so they sit in the knob grid
//! (`docs/research/block-displays.md` §3). One [`Cell`] draws a setting with options in the style
//! its options call for:
//!
//! - **Toggle** (the options are Off, On): a switch; a click flips it.
//! - **Pills** (two to [`PILLS`] options): a stack of pills, the picked one lit; a click picks.
//! - **Select** (more): the value in a box with ▾; a click opens the **palette** ([`palette`]),
//!   which takes the controls' column until an option is picked. The wheel steps without opening.
//!
//! [`Led`] is the read-only one: a light and a word for something the block reports (a gate
//! open, a compressor working). The **timed** knob (`ms | ♪` pills on a knob) is a knob cell with
//! modes (`knob::Modes`).
//!
//! A cell is the same for a live setting (a choice param: automatable, macros can step it) and
//! for one fixed when the graph is built (`patch::choices`, picking one rebuilds the graph): the
//! caller says what a pick sends ([`Cell::on_pick`]).

use patch::ChoiceValue;

use super::knob::{PARAM_SIZE, fit};
use super::theme;
use nice_plug_iced::iced::{
    Border, Center, Color, Element, Fill, Padding, Pixels, Point, Rectangle, Renderer, Size, Theme, alignment, mouse,
    widget::{
        Row, button,
        canvas::{self, Action, Event, Frame, Path, Stroke, Text},
        column, container, row, space, text,
        text::Alignment,
    },
};

/// A setting fixed when the graph is built was picked (`patch::choices`).
#[derive(Debug, Clone)]
pub struct Pick {
    pub block: String,
    pub name: &'static str,
    pub value: ChoiceValue,
}

/// Up to this many options show as pills; more as a select.
pub const PILLS: usize = 4;
const ROW_H: f32 = 14.5;
/// The content's middle (between the top line and the label), unscaled.
const MID_Y: f32 = 40.0;
const LABEL_Y: f32 = 72.0;

/// How a cell shows its options.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    Toggle,
    Pills,
    Select,
}

pub fn style(options: &[String]) -> Style {
    match options {
        [off, on] if off == "Off" && on == "On" => Style::Toggle,
        o if o.len() <= PILLS => Style::Pills,
        _ => Style::Select,
    }
}

pub struct Cell<'a, M> {
    pub label: String,
    pub options: Vec<String>,
    /// The option picked now.
    pub current: usize,
    /// What picking option `k` sends.
    pub on_pick: Box<dyn Fn(usize) -> M + 'a>,
    /// A select: what opens its palette.
    pub on_open: Option<M>,
    /// A patch's colours (the default surface): lit parts in `accent`, text in `ink`. `None` =
    /// the shell's.
    pub colours: Option<super::knob::Colours>,
}

#[derive(Default)]
pub struct State {
    hover: Option<Point>,
}

impl<M: Clone> Cell<'_, M> {
    fn style(&self) -> Style {
        style(&self.options)
    }

    fn rows(&self) -> impl Iterator<Item = (usize, Rectangle)> + '_ {
        let n = self.options.len();
        let top = MID_Y - n as f32 * ROW_H / 2.0;
        (0..n).map(move |i| (i, Rectangle::new(Point::new(7.0, top + i as f32 * ROW_H), Size::new(PARAM_SIZE.width - 14.0, ROW_H - 2.0))))
    }

    /// The switch's track and the select's box (unscaled).
    fn track() -> Rectangle {
        Rectangle::new(Point::new(PARAM_SIZE.width / 2.0 - 15.0, MID_Y - 9.0), Size::new(30.0, 18.0))
    }
    fn select_box() -> Rectangle {
        Rectangle::new(Point::new(5.0, MID_Y - 11.0), Size::new(PARAM_SIZE.width - 10.0, 22.0))
    }

    /// What a press at `local` does: pick an option, or open the palette.
    fn hit(&self, local: Point) -> Option<Hit> {
        match self.style() {
            Style::Toggle => (12.0..66.0).contains(&local.y).then_some(Hit::Pick(1 - self.current.min(1))),
            Style::Pills => self.rows().find(|(_, r)| r.contains(local)).map(|(i, _)| Hit::Pick(i)),
            Style::Select => Self::select_box().expand(4.0).contains(local).then_some(Hit::Open),
        }
    }

    fn pick(&self, i: usize) -> Option<Action<M>> {
        (i != self.current && i < self.options.len()).then(|| Action::publish((self.on_pick)(i)).and_capture())
    }
}

enum Hit {
    Pick(usize),
    Open,
}

impl<M: Clone> canvas::Program<M> for Cell<'_, M> {
    type State = State;

    fn update(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<M>> {
        let scale = bounds.width / PARAM_SIZE.width;
        let local = cursor.position_over(bounds).map(|p| Point::new((p.x - bounds.x) / scale, (p.y - bounds.y) / scale));
        let moved = state.hover != local;
        state.hover = local;
        let redraw = || moved.then(Action::request_redraw);
        let Some(local) = local else { return redraw() };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => match self.hit(local) {
                Some(Hit::Pick(i)) => self.pick(i).or_else(|| Some(Action::capture())),
                Some(Hit::Open) => self.on_open.clone().map(|m| Action::publish(m).and_capture()),
                None => redraw(),
            },
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y,
                };
                let n = self.options.len();
                let i = if dy > 0.0 { (self.current + 1).min(n - 1) } else if dy < 0.0 { self.current.saturating_sub(1) } else { return redraw() };
                self.pick(i).or_else(|| Some(Action::capture()))
            }
            _ => redraw(),
        }
    }

    fn draw(&self, state: &State, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut c = theme::c().clone();
        if let Some(k) = self.colours {
            // the patch's ink for text and tints, its accent for what's lit
            c.frame_ink = k.ink;
            c.frame_ink_2 = theme::alpha(k.ink, 0.85);
            c.frame_muted = theme::alpha(k.ink, 0.5);
            c.frame = k.accent;
        }
        let lit = self.colours.map_or(c.frame_ink, |k| k.accent);
        let lit_ink = self.colours.map_or(theme::c().frame, |_| theme::c().frame);
        let mut f = Frame::new(renderer, bounds.size());
        f.scale(bounds.width / PARAM_SIZE.width);
        let w = PARAM_SIZE.width;
        let hover = state.hover;
        f.fill(&Path::rounded_rectangle(Point::ORIGIN, PARAM_SIZE, 8.0.into()), theme::alpha(c.frame_ink, if hover.is_some() { 0.05 } else { 0.03 }));
        let label = |f: &mut Frame, s: &str, at: Point, size: f32, colour: Color, font| {
            f.fill_text(Text {
                content: fit(s, w - 12.0, size),
                position: at,
                color: colour,
                size: Pixels(size),
                font,
                align_x: Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        };
        match self.style() {
            Style::Toggle => {
                let on = self.current == 1;
                let t = Self::track();
                let over = hover.is_some_and(|p| (12.0..66.0).contains(&p.y));
                let track = if on { lit } else { theme::alpha(c.frame_ink, if over { 0.22 } else { 0.15 }) };
                f.fill(&Path::rounded_rectangle(t.position(), t.size(), (t.height / 2.0).into()), track);
                let r = t.height / 2.0 - 2.5;
                let x = if on { t.x + t.width - r - 2.5 } else { t.x + r + 2.5 };
                let knob = if on { lit_ink } else { c.frame_ink_2 };
                f.fill(&Path::circle(Point::new(x, t.center_y()), r), knob);
                label(&mut f, if on { "On" } else { "Off" }, Point::new(w / 2.0, MID_Y + 18.0), 9.0, if on { c.frame_ink } else { c.frame_muted }, theme::font::SANS);
            }
            Style::Pills => {
                for (i, r) in self.rows() {
                    let on = i == self.current;
                    let over = hover.is_some_and(|p| r.contains(p));
                    if on || over {
                        let fill = match (on, self.colours) {
                            (true, Some(_)) => lit,
                            (true, None) => theme::alpha(c.frame_ink, 0.14),
                            _ => theme::alpha(c.frame_ink, 0.06),
                        };
                        f.fill(&Path::rounded_rectangle(r.position(), r.size(), (r.height / 2.0).into()), fill);
                    }
                    let colour = match (on, self.colours) {
                        (true, Some(_)) => lit_ink,
                        (true, None) => c.frame_ink,
                        _ => c.frame_muted,
                    };
                    label(&mut f, &self.options[i], Point::new(w / 2.0, r.center_y()), 9.5, colour, theme::font::SANS);
                }
            }
            Style::Select => {
                let b = Self::select_box();
                let over = hover.is_some_and(|p| b.expand(4.0).contains(p));
                f.fill(&Path::rounded_rectangle(b.position(), b.size(), 5.0.into()), theme::alpha(c.frame_ink, if over { 0.12 } else { 0.08 }));
                let value = self.options.get(self.current).map_or("", |o| o.as_str());
                f.fill_text(Text {
                    content: fit(value, b.width - 16.0, 10.0),
                    position: Point::new(b.x + (b.width - 10.0) / 2.0, b.center_y()),
                    color: c.frame_ink,
                    size: Pixels(10.0),
                    font: theme::font::MONO,
                    align_x: Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    ..Text::default()
                });
                let (x, y) = (b.x + b.width - 8.0, b.center_y());
                let caret = Path::new(|p| {
                    p.move_to(Point::new(x - 3.0, y - 1.5));
                    p.line_to(Point::new(x, y + 1.5));
                    p.line_to(Point::new(x + 3.0, y - 1.5));
                });
                f.stroke(&caret, Stroke::default().with_color(theme::alpha(c.frame_ink, 0.6)).with_width(1.3));
                // where the value sits among the options
                let n = self.options.len();
                let span = (w - 16.0).min(n as f32 * 4.0);
                let x0 = (w - span) / 2.0;
                let at = x0 + span * self.current as f32 / (n - 1).max(1) as f32;
                f.fill(&Path::rectangle(Point::new(x0, MID_Y + 17.0), Size::new(span, 1.0)), theme::alpha(c.frame_ink, 0.15));
                f.fill(&Path::circle(Point::new(at, MID_Y + 17.5), 2.0), self.colours.map_or(theme::alpha(c.frame_ink, 0.8), |_| lit));
            }
        }
        label(&mut f, &self.label, Point::new(w / 2.0, LABEL_Y), 10.0, c.frame_ink_2, theme::font::SANS);
        vec![f.into_geometry()]
    }

    fn mouse_interaction(&self, state: &State, _: Rectangle, _: mouse::Cursor) -> mouse::Interaction {
        match state.hover.and_then(|p| self.hit(p)) {
            Some(Hit::Pick(i)) if i != self.current => mouse::Interaction::Pointer,
            Some(Hit::Open) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

/// The cell at a knob cell's size.
pub fn cell<'a, M: Clone + 'a>(c: Cell<'a, M>) -> Element<'a, M> {
    cell_scaled(c, 1.0)
}

/// The cell at `scale` × a knob cell's size (the default surface's are larger).
pub fn cell_scaled<'a, M: Clone + 'a>(c: Cell<'a, M>, scale: f32) -> Element<'a, M> {
    canvas::Canvas::new(c).width(PARAM_SIZE.width * scale).height(PARAM_SIZE.height * scale).into()
}

/// An open select: every option as a pill in a wrapping grid, over the controls' column
/// (`size`), with the setting's name and ✕. Picking closes it (the caller's `on_pick` does).
pub fn palette<'a, M: Clone + 'a>(label: &str, options: &[String], current: usize, size: Size, on_pick: impl Fn(usize) -> M + 'a, close: M) -> Element<'a, M> {
    let c = theme::c();
    let head = row![
        text(label.to_string()).size(11).font(theme::font::SANS_SEMIBOLD).color(c.frame_ink_2),
        space::horizontal().width(Fill),
        button(text("✕").size(11).color(c.frame_ink_2)).on_press(close).padding(Padding::from([1.0, 6.0])).style(theme::frame_ghost(false)),
    ]
    .align_y(Center)
    .height(22);
    // as wide as the longest label needs, as many per row as fit
    let longest = options.iter().map(|o| o.chars().count()).max().unwrap_or(1) as f32;
    let pill_w = (longest * 6.5 + 16.0).clamp(36.0, size.width);
    let pills = options.iter().enumerate().map(|(k, o)| {
        let on = k == current;
        button(container(text(o.clone()).size(10).font(theme::font::MONO).color(if on { c.frame } else { c.frame_ink })).center_x(Fill))
            .on_press(on_pick(k))
            .width(pill_w)
            .padding(Padding::from([3.0, 4.0]))
            .style(move |_: &Theme, status| {
                let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(if on { c.frame_ink } else { theme::alpha(c.frame_ink, if hover { 0.12 } else { 0.06 }) }.into()),
                    border: Border { radius: theme::radius(theme::RADIUS_PILL), ..Default::default() },
                    ..Default::default()
                }
            })
            .into()
    });
    let grid = Row::with_children(pills).spacing(5).wrap().vertical_spacing(5);
    container(column![head, grid].spacing(6))
        .width(size.width)
        .height(size.height)
        .padding(8)
        .style(move |_: &Theme| container::Style {
            background: Some(theme::alpha(c.frame_ink, 0.04).into()),
            border: Border { radius: theme::radius(8.0), width: 1.0, color: c.frame_hairline },
            ..Default::default()
        })
        .into()
}

/// A read-only light: lit or not, a word for what it says.
pub struct Led {
    pub label: &'static str,
    pub lit: bool,
    pub colour: Color,
}

impl<M> canvas::Program<M> for Led {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let c = theme::c();
        let mut f = Frame::new(renderer, bounds.size());
        f.scale(bounds.width / PARAM_SIZE.width);
        let w = PARAM_SIZE.width;
        f.fill(&Path::rounded_rectangle(Point::ORIGIN, PARAM_SIZE, 8.0.into()), theme::alpha(c.frame_ink, 0.03));
        let at = Point::new(w / 2.0, MID_Y - 2.0);
        if self.lit {
            f.fill(&Path::circle(at, 11.0), theme::alpha(self.colour, 0.12));
            f.fill(&Path::circle(at, 7.5), theme::alpha(self.colour, 0.25));
            f.fill(&Path::circle(at, 5.0), self.colour);
        } else {
            f.fill(&Path::circle(at, 5.0), theme::alpha(c.frame_ink, 0.12));
            f.stroke(&Path::circle(at, 5.0), Stroke::default().with_color(theme::alpha(c.frame_ink, 0.2)).with_width(1.0));
        }
        for (s, y, size, colour) in [(self.label, LABEL_Y, 10.0, c.frame_ink_2), (if self.lit { "on" } else { "off" }, MID_Y + 16.0, 9.0, c.frame_muted)] {
            f.fill_text(Text {
                content: s.to_string(),
                position: Point::new(w / 2.0, y),
                color: colour,
                size: Pixels(size),
                font: theme::font::SANS,
                align_x: Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        }
        vec![f.into_geometry()]
    }
}

pub fn led<'a, M: 'a>(l: Led) -> Element<'a, M> {
    canvas::Canvas::new(l).width(PARAM_SIZE.width).height(PARAM_SIZE.height).into()
}
