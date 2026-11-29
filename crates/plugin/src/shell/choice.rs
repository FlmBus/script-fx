//! A choice cell (`patch::choices`): a block setting that isn't a knob, in a cell of a knob's
//! size, so it sits in the knob grid (`docs/research/block-displays.md` §3).
//!
//! - Two or three options: a list, the picked one lit; a click picks.
//! - More (a lookahead, a phaser's stages): `‹ value ›`; a click on the left or right half steps
//!   (no wrap), the wheel steps too.
//!
//! The label sits where a knob's does.

use patch::{Choice, ChoiceValue};

use super::knob::{PARAM_SIZE, fit};
use super::theme;
use nice_plug_iced::iced::{
    Element, Pixels, Point, Rectangle, Renderer, Size, Theme,
    alignment, mouse,
    widget::{
        canvas::{self, Action, Event, Frame, Path, Stroke, Text},
        text::Alignment,
    },
};

/// The user picked a value.
#[derive(Debug, Clone)]
pub struct Pick {
    pub block: String,
    pub name: &'static str,
    pub value: ChoiceValue,
}

pub struct Cell {
    pub block: String,
    pub choice: Choice,
    /// The option picked now.
    pub current: usize,
}

/// Lists up to this many options; more get the stepper.
const LIST: usize = 3;
const ROW_H: f32 = 15.0;
/// The content's middle (between the top line and the label), unscaled.
const MID_Y: f32 = 40.0;
const LABEL_Y: f32 = 72.0;

#[derive(Default)]
pub struct State {
    hover: Option<Point>,
}

impl Cell {
    fn rows(&self) -> impl Iterator<Item = (usize, Rectangle)> + '_ {
        let n = self.choice.options.len();
        let top = MID_Y - n as f32 * ROW_H / 2.0;
        (0..n).map(move |i| (i, Rectangle::new(Point::new(6.0, top + i as f32 * ROW_H), Size::new(PARAM_SIZE.width - 12.0, ROW_H - 1.0))))
    }

    /// Which option a press at `local` picks.
    fn hit(&self, local: Point) -> Option<usize> {
        let n = self.choice.options.len();
        if n <= LIST {
            return self.rows().find(|(_, r)| r.contains(local)).map(|(i, _)| i);
        }
        if !(18.0..64.0).contains(&local.y) {
            return None;
        }
        Some(if local.x < PARAM_SIZE.width / 2.0 { self.current.saturating_sub(1) } else { (self.current + 1).min(n - 1) })
    }

    fn pick<M: From<Pick>>(&self, i: usize) -> Option<Action<M>> {
        let (value, _) = self.choice.options.get(i)?;
        (i != self.current).then(|| Action::publish(M::from(Pick { block: self.block.clone(), name: self.choice.name, value: value.clone() })).and_capture())
    }
}

impl<M: From<Pick>> canvas::Program<M> for Cell {
    type State = State;

    fn update(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<M>> {
        let scale = bounds.width / PARAM_SIZE.width;
        let local = cursor.position_over(bounds).map(|p| Point::new((p.x - bounds.x) / scale, (p.y - bounds.y) / scale));
        let moved = state.hover != local;
        state.hover = local;
        let redraw = || moved.then(Action::request_redraw);
        let Some(local) = local else { return redraw() };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(i) = self.hit(local) else { return redraw() };
                self.pick(i).or_else(|| Some(Action::capture()))
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y,
                };
                let n = self.choice.options.len();
                let i = if dy > 0.0 { (self.current + 1).min(n - 1) } else if dy < 0.0 { self.current.saturating_sub(1) } else { return redraw() };
                self.pick(i).or_else(|| Some(Action::capture()))
            }
            _ => redraw(),
        }
    }

    fn draw(&self, state: &State, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let c = theme::c();
        let mut f = Frame::new(renderer, bounds.size());
        f.scale(bounds.width / PARAM_SIZE.width);
        let w = PARAM_SIZE.width;
        let hover = state.hover;
        f.fill(&Path::rounded_rectangle(Point::ORIGIN, PARAM_SIZE, 8.0.into()), theme::alpha(c.frame_ink, if hover.is_some() { 0.05 } else { 0.03 }));
        let text = |f: &mut Frame, s: &str, at: Point, size: f32, colour, font| {
            f.fill_text(Text {
                content: fit(s, w - 10.0, size),
                position: at,
                color: colour,
                size: Pixels(size),
                font,
                align_x: Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        };
        let n = self.choice.options.len();
        if n <= LIST {
            for (i, r) in self.rows() {
                let on = i == self.current;
                let over = hover.is_some_and(|p| r.contains(p));
                if on || over {
                    f.fill(&Path::rounded_rectangle(r.position(), r.size(), 4.0.into()), theme::alpha(c.frame_ink, if on { 0.12 } else { 0.05 }));
                }
                let colour = if on { c.frame_ink } else { c.frame_muted };
                text(&mut f, &self.choice.options[i].1, Point::new(w / 2.0, r.center_y()), 9.5, colour, theme::font::SANS);
            }
        } else {
            let value = self.choice.options.get(self.current).map_or("", |o| o.1.as_str());
            f.fill_text(Text {
                content: fit(value, w - 24.0, 10.0),
                position: Point::new(w / 2.0, MID_Y),
                color: c.frame_ink,
                size: Pixels(10.0),
                font: theme::font::MONO,
                align_x: Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
            // ‹ ›, faint where there's nothing further that way.
            for (left, x) in [(true, 6.0), (false, w - 6.0)] {
                let live = if left { self.current > 0 } else { self.current + 1 < n };
                let over = hover.is_some_and(|p| (18.0..64.0).contains(&p.y) && (p.x < w / 2.0) == left);
                let colour = theme::alpha(c.frame_ink, if !live { 0.15 } else if over { 0.9 } else { 0.45 });
                let d = if left { 1.0 } else { -1.0 };
                let chevron = Path::new(|b| {
                    b.move_to(Point::new(x + 2.0 * d, MID_Y - 4.0));
                    b.line_to(Point::new(x - 2.0 * d, MID_Y));
                    b.line_to(Point::new(x + 2.0 * d, MID_Y + 4.0));
                });
                f.stroke(&chevron, Stroke::default().with_color(colour).with_width(1.5));
            }
            // Where the value sits among the options.
            let dots = n as f32;
            for i in 0..n {
                let x = w / 2.0 + (i as f32 - (dots - 1.0) / 2.0) * 5.0;
                let on = i == self.current;
                f.fill(&Path::circle(Point::new(x, MID_Y + 12.0), if on { 1.6 } else { 1.1 }), theme::alpha(c.frame_ink, if on { 0.8 } else { 0.2 }));
            }
        }
        text(&mut f, self.choice.label, Point::new(w / 2.0, LABEL_Y), 10.0, c.frame_ink_2, theme::font::SANS);
        vec![f.into_geometry()]
    }

    fn mouse_interaction(&self, state: &State, _: Rectangle, _: mouse::Cursor) -> mouse::Interaction {
        match state.hover {
            Some(p) if self.hit(p).is_some_and(|i| i != self.current) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

/// The cell at a knob cell's size.
pub fn cell<'a, M: From<Pick> + 'a>(c: Cell) -> Element<'a, M> {
    canvas::Canvas::new(c).width(PARAM_SIZE.width).height(PARAM_SIZE.height).into()
}
