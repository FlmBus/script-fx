//! The chat sheet: a paper card floating over the right side of the patch window.
//! Chats are global (not per patch); for now there is one, "Main".
//! Listen lives here: a capture's analysis is posted into the chat and attached to the next
//! message. The conversation itself is `assistant::Assistant`; this holds what the view needs of it.

use std::sync::Arc;

use nice_plug_iced::iced::{
    Border, Center, Element, Fill, Padding, Right, Theme,
    keyboard::{Key, key::Named},
    widget::{self, button, column, container, markdown, row, scrollable, space, text, text_editor, text_editor::Binding, text_input},
};
use llm::{Pick, Question};

use super::{icons, sheet, theme};
use crate::assistant::{Assistant, Item};
use crate::listen::{self, CaptureResult, Status};

pub struct Chat {
    draft: text_editor::Content,
    /// The assistant's log, parsed for display (same indices).
    log: Vec<Entry>,
    /// Goes with the next message.
    attached: Option<Arc<CaptureResult>>,
    /// Which of its tracks (`Assistant::include`).
    include: Vec<bool>,
    /// What the running turn is doing.
    activity: Option<String>,
    /// The log shows its end: new entries scroll into view. Scrolling up to read turns it off.
    at_end: bool,
    /// Frames left that scroll to the end (the first may still see the log without the new entry).
    follow: u8,
}

enum Entry {
    User { text: String, capture: Option<Arc<CaptureResult>> },
    Reply(markdown::Content),
    Change { label: String, undone: bool },
    Ask(AskCard),
    Error(String),
    NewChat,
}

/// The model's questions as a card, one question at a time: clickable options, an "Other"
/// field and "Needs clarification" per question, Back / Next between them.
struct AskCard {
    reply: String,
    questions: Vec<Question>,
    /// The user's picks so far (the final ones once answered).
    picks: Vec<Pick>,
    /// The question on screen.
    step: usize,
    /// The turn waits on this card.
    open: bool,
    answered: bool,
}

impl AskCard {
    /// Every question has an answer.
    fn ready(&self) -> bool {
        self.picks.iter().all(answered)
    }

    fn last(&self) -> bool {
        self.step + 1 >= self.questions.len()
    }
}

fn answered(p: &Pick) -> bool {
    p.clarify || !p.labels.is_empty() || !p.other.trim().is_empty()
}

#[derive(Debug, Clone)]
pub enum Message {
    Edit(text_editor::Action),
    Send,
    Cancel,
    /// Undo the change at this index of the log.
    Undo(usize),
    Close,
    Link,
    Listen,
    StopListen,
    CancelListen,
    CycleLength,
    Detach,
    /// Tick or untick a track of the attached capture.
    ToggleTrack(usize),
    Scrolled(scrollable::Viewport),
    /// Card at this log index, question, option.
    Pick(usize, usize, usize),
    Other(usize, usize, String),
    /// Toggle "needs clarification" on a question.
    Clarify(usize, usize),
    /// Card, step to show.
    Step(usize, usize),
    /// Enter in the "Other" field: Next, or Answer on the last question.
    Submit(usize),
    Answer(usize),
    /// Answer with nothing: the model decides.
    Skip(usize),
}

/// What the shell has to act on.
pub enum Event {
    Send(String),
    Cancel,
    Undo(usize),
    Detach,
    Close,
    Listen,
    StopListen,
    CancelListen,
    CycleLength,
    ToggleTrack(usize),
    Answer(usize, Vec<Pick>),
}

impl Chat {
    pub fn new() -> Self {
        Self { draft: text_editor::Content::new(), log: Vec::new(), attached: None, include: Vec::new(), activity: None, at_end: true, follow: 0 }
    }

    /// Once per frame: what's new in the conversation.
    pub fn sync(&mut self, a: &Assistant) {
        if self.log.len() < a.log.len() && self.at_end {
            self.follow = 2;
        }
        for item in &a.log[self.log.len()..] {
            self.log.push(match item {
                Item::User { text, capture } => Entry::User { text: text.clone(), capture: capture.clone() },
                Item::Reply(text) => Entry::Reply(markdown::Content::parse(text)),
                Item::Capture(c) => Entry::Reply(markdown::Content::parse(&c.summary_markdown())),
                Item::Change(c) => Entry::Change {
                    label: format!("{} {}", if c.applied.is_new { "Created" } else { "Changed" }, c.applied.folder),
                    undone: c.undone,
                },
                Item::Ask(q) => Entry::Ask(AskCard {
                    reply: q.reply.clone(),
                    questions: q.questions.clone(),
                    picks: vec![Pick::default(); q.questions.len()],
                    step: 0,
                    open: false,
                    answered: false,
                }),
                Item::Error(text) => Entry::Error(text.clone()),
                Item::NewChat => Entry::NewChat,
            });
        }
        let open = a.open_question();
        for (i, (e, item)) in self.log.iter_mut().zip(&a.log).enumerate() {
            match (e, item) {
                (Entry::Change { undone, .. }, Item::Change(c)) => *undone = c.undone,
                (Entry::Ask(card), Item::Ask(q)) => {
                    card.open = open == Some(i);
                    if let (false, Some(picks)) = (card.answered, &q.picks) {
                        card.picks = picks.clone();
                        card.answered = true;
                    }
                }
                _ => {}
            }
        }
        self.attached = a.attached.clone();
        self.include.clone_from(&a.include);
        self.activity = a.activity();
    }

    /// Scroll to the newest entry (the sheet opens).
    pub fn to_end(&mut self) {
        self.at_end = true;
        self.follow = 2;
    }

    /// Once per frame: whether to scroll the log to its end now.
    pub fn take_follow(&mut self) -> bool {
        let follow = self.follow > 0;
        self.follow = self.follow.saturating_sub(1);
        follow
    }

    pub fn log_id() -> widget::Id {
        widget::Id::new("chat-log")
    }

    /// The message went out.
    pub fn sent(&mut self) {
        self.draft = text_editor::Content::new();
    }

    pub fn update(&mut self, message: Message) -> Option<Event> {
        match message {
            Message::Edit(action) => self.draft.perform(action),
            Message::Send => {
                let text = self.draft.text().trim().to_string();
                if !text.is_empty() && self.activity.is_none() {
                    return Some(Event::Send(text));
                }
            }
            Message::Cancel => return Some(Event::Cancel),
            Message::Undo(i) => return Some(Event::Undo(i)),
            Message::Close => return Some(Event::Close),
            Message::Listen => return Some(Event::Listen),
            Message::StopListen => return Some(Event::StopListen),
            Message::CancelListen => return Some(Event::CancelListen),
            Message::CycleLength => return Some(Event::CycleLength),
            Message::Detach => return Some(Event::Detach),
            Message::ToggleTrack(i) => return Some(Event::ToggleTrack(i)),
            Message::Scrolled(v) => {
                let y = v.relative_offset().y;
                // NaN: everything fits.
                self.at_end = y.is_nan() || y > 0.98;
            }
            Message::Link => {}
            Message::Pick(i, q, o) => {
                if let Some(Entry::Ask(card)) = self.log.get_mut(i).filter(|e| matches!(e, Entry::Ask(c) if c.open)) {
                    let (question, pick) = (card.questions.get(q)?, card.picks.get_mut(q)?);
                    let label = question.options.get(o).map(|c| c.label.clone())?;
                    let had = pick.labels.contains(&label);
                    pick.clarify = false;
                    if question.multi {
                        pick.labels.retain(|l| *l != label);
                        if !had {
                            pick.labels.push(label);
                        }
                    } else {
                        pick.labels = if had { vec![] } else { vec![label] };
                        pick.other.clear();
                    }
                }
            }
            Message::Other(i, q, text) => {
                if let Some(Entry::Ask(card)) = self.log.get_mut(i) {
                    let multi = card.questions.get(q).is_some_and(|q| q.multi);
                    if let Some(pick) = card.picks.get_mut(q) {
                        if !multi {
                            pick.labels.clear();
                        }
                        pick.clarify = false;
                        pick.other = text;
                    }
                }
            }
            Message::Clarify(i, q) => {
                if let Some(Entry::Ask(card)) = self.log.get_mut(i).filter(|e| matches!(e, Entry::Ask(c) if c.open))
                    && let Some(pick) = card.picks.get_mut(q)
                {
                    *pick = Pick { clarify: !pick.clarify, ..Pick::default() };
                }
            }
            Message::Step(i, to) => {
                if let Some(Entry::Ask(card)) = self.log.get_mut(i)
                    && to < card.questions.len()
                {
                    card.step = to;
                }
            }
            Message::Submit(i) => {
                if let Some(Entry::Ask(card)) = self.log.get_mut(i)
                    && card.open
                    && card.picks.get(card.step).is_some_and(answered)
                {
                    if !card.last() {
                        card.step += 1;
                    } else if card.ready() {
                        return Some(Event::Answer(i, card.picks.clone()));
                    }
                }
            }
            Message::Answer(i) => {
                if let Some(Entry::Ask(card)) = self.log.get(i)
                    && card.open
                    && card.ready()
                {
                    return Some(Event::Answer(i, card.picks.clone()));
                }
            }
            Message::Skip(i) => {
                if let Some(Entry::Ask(card)) = self.log.get(i)
                    && card.open
                {
                    return Some(Event::Answer(i, vec![Pick::default(); card.questions.len()]));
                }
            }
        }
        None
    }

    pub fn view<'a>(&'a self, status: Status, seconds: f32) -> Element<'a, Message> {
        let header = sheet::header("Chat", "Main", Message::Close);

        let body: Element<'a, Message> = if self.log.is_empty() {
            container(
                text("Ask for a new patch or changes to the loaded one. Listen captures what your track sounds like before and after the chain; the capture goes with your next message.")
                    .size(12)
                    .font(theme::font::PAPER)
                    .color(theme::c().paper_muted)
                    .line_height(1.5),
            )
            .padding(16)
            .into()
        } else {
            scrollable(
                column(self.log.iter().enumerate().map(|(i, e)| entry(i, e)))
                    .spacing(14)
                    .padding(Padding { top: 14.0, bottom: 14.0, left: 16.0, right: 16.0 }),
            )
            .id(Self::log_id())
            .on_scroll(Message::Scrolled)
            .direction(theme::thin_scrollbar())
            .style(theme::paper_scrollbar)
            .into()
        };

        let listen_row: Element<'a, Message> = match status {
            Status::Idle => row![
                sheet::small(
                    row![icons::icon(icons::HEADPHONES, 11.0, 2.2, theme::c().signal_ink), sheet::label("Listen")].spacing(6).align_y(Center),
                    Some(Message::Listen)
                ),
                sheet::small(sheet::label(format!("{:.0} s ▾", seconds)), Some(Message::CycleLength)),
                text("records every ScriptFX; pick the tracks after").size(11).font(theme::font::PAPER).color(theme::c().paper_muted),
            ]
            .spacing(5)
            .align_y(Center)
            .into(),
            Status::Following => row![
                icons::icon(icons::HEADPHONES, 11.0, 2.2, theme::c().signal_ink),
                text("Another ScriptFX is recording this track for its Listen.").size(11.5).font(theme::font::PAPER).color(theme::c().paper_ink),
            ]
            .spacing(6)
            .align_y(Center)
            .height(26)
            .into(),
            Status::Armed | Status::Recording { .. } | Status::Analyzing => {
                let what = match status {
                    Status::Armed => "Play your track. Listening starts with the first signal.".to_string(),
                    Status::Recording { seconds, of } => format!("Listening… {seconds:.1} / {of:.0} s"),
                    _ => "Analyzing…".to_string(),
                };
                let mut r = row![
                    icons::icon(icons::HEADPHONES, 11.0, 2.2, theme::c().signal_ink),
                    text(what).size(11.5).font(theme::font::PAPER).color(theme::c().paper_ink),
                    space::horizontal(),
                ]
                .spacing(6)
                .align_y(Center);
                if let Status::Recording { seconds, .. } = status {
                    r = r.push(sheet::small(sheet::label("Stop"), (seconds >= listen::MIN_SECONDS).then_some(Message::StopListen)));
                }
                if status != Status::Analyzing {
                    r = r.push(sheet::small(sheet::label("Cancel"), Some(Message::CancelListen)));
                }
                r.height(26).into()
            }
        };

        let mut footer = column![listen_row].spacing(7).padding(Padding { top: 10.0, right: 12.0, bottom: 12.0, left: 12.0 });
        if let Some(activity) = &self.activity {
            footer = footer.push(
                row![
                    text(activity.as_str()).size(11.5).font(theme::font::PAPER).color(theme::c().paper_ink),
                    space::horizontal(),
                    sheet::small(sheet::label("Cancel"), Some(Message::Cancel)),
                ]
                .align_y(Center),
            );
        }
        if let Some(c) = &self.attached {
            if c.tracks.len() > 1 {
                footer = footer.push(track_picks(c, &self.include));
            }
            let ticked = self.include.iter().filter(|t| **t).count();
            footer = footer.push(
                row![
                    capture_chip(c, (c.tracks.len() > 1).then_some(ticked)),
                    button(container(icons::icon(icons::CLOSE, 9.0, 2.5, theme::c().paper_muted)).center(Fill))
                        .on_press(Message::Detach)
                        .width(20)
                        .height(20)
                        .padding(0)
                        .style(theme::paper_bare),
                ]
                .spacing(4)
                .align_y(Center),
            );
        }
        footer = footer.push(
            row![
                text_editor(&self.draft)
                    .placeholder("Ask for a patch or a change…")
                    .on_action(Message::Edit)
                    .key_binding(|key| {
                        // Enter sends, Shift+Enter inserts a newline.
                        if key.key == Key::Named(Named::Enter) && !key.modifiers.shift() {
                            Some(Binding::Custom(Message::Send))
                        } else {
                            Binding::from_key_press(key)
                        }
                    })
                    .height(52)
                    .padding(Padding { top: 8.0, bottom: 8.0, left: 11.0, right: 11.0 })
                    .font(theme::font::PAPER)
                    .size(12.5)
                    .style(theme::paper_editor),
                button(container(text("Send").size(12.5).font(theme::font::PAPER_SEMIBOLD)).center_y(Fill))
                    .on_press_maybe(self.activity.is_none().then_some(Message::Send))
                    .height(52)
                    .padding(Padding { left: 16.0, right: 16.0, ..Padding::ZERO })
                    .style(theme::signal),
            ]
            .spacing(6),
        );

        sheet::frame(column![header, sheet::divider(), container(body).height(Fill), sheet::divider(), footer])
    }
}

/// The attached capture's tracks as pills to tick: which of them go with the next message.
fn track_picks<'a>(c: &CaptureResult, include: &[bool]) -> Element<'a, Message> {
    let pills = c.tracks.iter().enumerate().map(|(i, t)| {
        let on = include.get(i).copied().unwrap_or(true);
        let col = theme::c();
        let dot_color = t.color.map_or(col.paper_muted, |[r, g, b]| nice_plug_iced::iced::Color::from_rgb8(r, g, b));
        let mut name = t.display_name(i);
        if t.silent {
            name.push_str(" · silent");
        }
        let label = row![
            container(space::horizontal().width(7).height(7)).style(move |_: &Theme| container::Style {
                background: Some(if on { dot_color } else { theme::alpha(dot_color, 0.35) }.into()),
                border: Border { radius: theme::radius(3.5), ..Default::default() },
                ..Default::default()
            }),
            text(name).size(11).font(if t.focus { theme::font::PAPER_SEMIBOLD } else { theme::font::PAPER }).color(if on { col.paper_ink } else { col.paper_muted }),
            icons::icon(if on { icons::CHECK } else { icons::PLUS }, 8.0, 2.5, if on { col.paper_ink } else { col.paper_muted }),
        ]
        .spacing(6)
        .align_y(Center);
        button(label)
            .on_press(Message::ToggleTrack(i))
            .padding(Padding { top: 3.0, bottom: 3.0, left: 9.0, right: 9.0 })
            .style(move |t: &Theme, s| {
                let mut st = theme::paper_bare(t, s);
                st.border = Border { radius: theme::radius(theme::RADIUS_PILL), width: 1.0, color: if on { col.paper_line } else { theme::alpha(col.paper_line, 0.5) } };
                if on {
                    st.background = Some(col.paper_raised.into());
                }
                st
            })
            .into()
    });
    widget::Row::with_children(pills).spacing(4).wrap().vertical_spacing(4).into()
}

/// `ticked`: of a multi-track capture, how many tracks go along.
fn capture_chip<'a>(c: &CaptureResult, ticked: Option<usize>) -> Element<'a, Message> {
    let label = match ticked {
        Some(n) => format!("Capture · {:.1} s · {n} of {} tracks", c.seconds, c.tracks.len()),
        None => format!("Capture · {}", c.label()),
    };
    container(
        row![
            icons::icon(icons::HEADPHONES, 11.0, 2.2, theme::c().signal_ink),
            text(label).size(11).font(theme::font::PAPER).color(theme::c().paper_ink_3)
        ]
        .spacing(6)
        .align_y(Center),
    )
    .padding(Padding { top: 3.0, bottom: 3.0, left: 10.0, right: 10.0 })
    .style(|t: &Theme| container::Style {
        border: Border { radius: theme::radius(theme::RADIUS_PILL), ..theme::paper_raised(t).border },
        ..theme::paper_raised(t)
    })
    .into()
}

fn entry(index: usize, e: &Entry) -> Element<'_, Message> {
    match e {
        Entry::User { text: body, capture } => {
            let bubble = container(text(body.as_str()).size(12.5).font(theme::font::PAPER).color(theme::c().on_paper_ink).line_height(1.45))
                .padding(Padding { top: 8.0, bottom: 8.0, left: 12.0, right: 12.0 })
                .max_width(270)
                .style(|_: &Theme| container::Style {
                    background: Some(theme::c().paper_ink.into()),
                    border: Border { radius: theme::radius(14.0).bottom_right(4.0), ..Default::default() },
                    ..Default::default()
                });
            let mut col = column![bubble].spacing(5).align_x(Right);
            if let Some(c) = capture {
                col = col.push(capture_chip(c, None));
            }
            container(col).width(Fill).align_x(Right).into()
        }
        Entry::Reply(md) => container(markdown::view(md.items(), sheet::markdown_settings()).map(|_| Message::Link))
            .style(|_: &Theme| container::Style { text_color: Some(theme::c().paper_ink_2), ..Default::default() })
            .into(),
        Entry::Change { label, undone } => row![
            text(if *undone { format!("{label} · undone") } else { label.clone() })
                .size(11.5)
                .font(theme::font::PAPER_SEMIBOLD)
                .color(theme::c().paper_muted)
                .width(Fill),
        ]
        .push(if *undone { None } else { Some(sheet::small(sheet::label("Undo"), Some(Message::Undo(index)))) })
        .align_y(Center)
        .into(),
        Entry::Ask(card) => ask_card(index, card),
        Entry::NewChat => row![
            container(sheet::divider()).width(Fill),
            text("New chat").size(11).font(theme::font::PAPER_SEMIBOLD).color(theme::c().paper_muted),
            container(sheet::divider()).width(Fill),
        ]
        .spacing(8)
        .align_y(Center)
        .into(),
        Entry::Error(body) => text(body.as_str()).size(12).font(theme::font::PAPER).color(theme::c().led_clip).line_height(1.45).into(),
    }
}

fn ask_card(index: usize, card: &AskCard) -> Element<'_, Message> {
    let c = theme::c();
    let mut col = column![].spacing(10);
    if !card.reply.trim().is_empty() {
        col = col.push(text(card.reply.as_str()).size(12.5).font(theme::font::PAPER).color(c.paper_ink_2).line_height(1.45));
    }
    if !card.open {
        // Answered (or the turn ended): what was asked and what came back, small.
        let lines = card.questions.iter().zip(&card.picks).map(|(q, p)| {
            let mut said = p.labels.join(", ");
            if !p.other.trim().is_empty() {
                said = if said.is_empty() { p.other.trim().to_string() } else { format!("{said}, {}", p.other.trim()) };
            }
            let said = match (card.answered, p.clarify, said.is_empty()) {
                (false, _, _) => "not answered".to_string(),
                (true, true, _) => "needs clarification".to_string(),
                (true, false, true) => "skipped".to_string(),
                (true, false, false) => said,
            };
            row![
                text(format!("{}:", q.header)).size(11.5).font(theme::font::PAPER_SEMIBOLD).color(c.paper_muted),
                text(said).size(11.5).font(theme::font::PAPER).color(c.paper_ink_3),
            ]
            .spacing(5)
            .into()
        });
        return col.push(column(lines).spacing(3)).into();
    }
    let (qi, n) = (card.step.min(card.questions.len().saturating_sub(1)), card.questions.len());
    let (Some(q), Some(pick)) = (card.questions.get(qi), card.picks.get(qi)) else { return col.into() };
    let mut top = row![text(q.header.to_uppercase()).size(10).font(theme::font::PAPER_SEMIBOLD).color(c.paper_muted)].align_y(Center);
    if n > 1 {
        top = top.push(space::horizontal()).push(text(format!("{} of {n}", qi + 1)).size(10).font(theme::font::PAPER).color(c.paper_muted));
    }
    let mut head = column![top, text(q.question.as_str()).size(12.5).font(theme::font::PAPER_SEMIBOLD).color(c.paper_ink).line_height(1.4)].spacing(3);
    if q.multi {
        head = head.push(text("Pick any that fit.").size(11).font(theme::font::PAPER).color(c.paper_muted));
    }
    let mut options = column![].spacing(5);
    for (oi, o) in q.options.iter().enumerate() {
        options = options.push(option(&o.label, &o.description, pick.labels.contains(&o.label), q.multi, Message::Pick(index, qi, oi)));
    }
    options = options.push(other(&pick.other, index, qi));
    options = options.push(option("Needs clarification", "The assistant explains this question first.", pick.clarify, false, Message::Clarify(index, qi)));
    let body = column![head, container(options).padding(Padding { top: 5.0, ..Padding::ZERO })].spacing(3);

    let mut buttons = row![space::horizontal(), sheet::small(sheet::label("Skip"), Some(Message::Skip(index)))].spacing(6).align_y(Center);
    if qi > 0 {
        buttons = buttons.push(sheet::small(sheet::label("Back"), Some(Message::Step(index, qi - 1))));
    }
    let (label, msg) = if card.last() { ("Answer", card.ready().then_some(Message::Answer(index))) } else { ("Next", answered(pick).then_some(Message::Step(index, qi + 1))) };
    buttons = buttons.push(
        button(container(text(label).size(12).font(theme::font::PAPER_SEMIBOLD)).center_y(Fill))
            .on_press_maybe(msg)
            .height(26)
            .padding(Padding { left: 14.0, right: 14.0, ..Padding::ZERO })
            .style(theme::signal),
    );
    let body = column![body, buttons].spacing(14);
    col.push(container(body).padding(12).width(Fill).style(theme::paper_raised)).into()
}

/// One option: a radio dot or a check box, the label and what it means.
fn option<'a>(label: &'a str, description: &'a str, on: bool, multi: bool, msg: Message) -> Element<'a, Message> {
    let c = theme::c();
    let mark = container(space::horizontal().width(0))
        .width(12)
        .height(12)
        .style(move |_: &Theme| container::Style {
            background: on.then(|| c.signal_ink.into()),
            border: Border {
                radius: theme::radius(if multi { 3.0 } else { 6.0 }),
                width: if on { 0.0 } else { 1.5 },
                color: c.paper_muted,
            },
            ..Default::default()
        });
    let mut words = column![text(label).size(12).font(theme::font::PAPER_SEMIBOLD).color(c.paper_ink)].spacing(1);
    if !description.trim().is_empty() {
        words = words.push(text(description).size(11).font(theme::font::PAPER).color(c.paper_muted).line_height(1.35));
    }
    button(row![container(mark).padding(Padding { top: 2.0, ..Padding::ZERO }), words].spacing(9))
        .on_press(msg)
        .width(Fill)
        .padding(Padding { top: 7.0, bottom: 7.0, left: 10.0, right: 10.0 })
        .style(move |t: &Theme, status| {
            let mut s = theme::paper_small(t, status);
            if on {
                s.border.color = c.signal_ink;
                s.background = Some(theme::alpha(c.signal, 0.08).into());
            }
            s
        })
        .into()
}

/// The user's own answer.
fn other<'a>(value: &'a str, index: usize, q: usize) -> Element<'a, Message> {
    let c = theme::c();
    text_input("Other…", value)
        .on_input(move |s| Message::Other(index, q, s))
        .on_submit(Message::Submit(index))
        .size(12)
        .font(theme::font::PAPER)
        .padding(Padding { top: 6.0, bottom: 6.0, left: 10.0, right: 10.0 })
        .style(move |_: &Theme, status| text_input::Style {
            background: c.paper_raised.into(),
            border: Border {
                radius: theme::radius(theme::RADIUS_BUTTON),
                width: 1.0,
                color: if matches!(status, text_input::Status::Focused { .. }) || !value.trim().is_empty() { c.paper_muted } else { c.paper_line },
            },
            icon: c.paper_muted,
            placeholder: c.paper_muted,
            value: c.paper_ink,
            selection: theme::alpha(c.signal, 0.3),
        })
        .into()
}
