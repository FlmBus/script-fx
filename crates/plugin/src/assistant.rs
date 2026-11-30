//! The chat's state and its LLM worker. Lives in `Shared`, so a chat and a running turn survive
//! closing the editor; the worker only reports back, the shell writes and loads patches.
//! Not saved to disk yet, and one chat per plugin instance.

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use llm::{Applied, Backend, Cancel, ClaudeCli, Error, Message, Model, OpenAiCompat, Outcome, Pick, Progress, Question, Role, Turn};

use crate::listen::CaptureResult;
use crate::patches_root;
use crate::user_settings::{Ai, Provider};

const KEYCHAIN_SERVICE: &str = "ScriptFX";

pub enum Item {
    User { text: String, capture: Option<Arc<CaptureResult>> },
    Reply(String),
    Capture(Arc<CaptureResult>),
    Change(Change),
    /// The model's questions; the turn waits until they're answered.
    Ask(Ask),
    Error(String),
    /// A new conversation: the model sees nothing from before it.
    NewChat,
}

/// A patch change the assistant made.
pub struct Change {
    pub applied: Applied,
    /// The patch that was loaded before a new one was.
    pub previous: Option<String>,
    pub undone: bool,
}

pub struct Ask {
    /// The line above the questions.
    pub reply: String,
    pub questions: Vec<Question>,
    /// None: still open (or the turn ended without an answer).
    pub picks: Option<Vec<Pick>>,
}

#[derive(Default)]
struct JobState {
    progress: Option<Progress>,
    /// Questions the worker waits on, until the log has them.
    asking: Option<(String, Vec<Question>)>,
    /// The user's answer, for the waiting worker.
    picks: Option<Vec<Pick>>,
    done: Option<Result<Outcome, Error>>,
}

struct Job {
    cancel: Cancel,
    state: Arc<Mutex<JobState>>,
    thread: Option<JoinHandle<()>>,
    started: Instant,
    /// The log index of the questions the turn waits on.
    open: Option<usize>,
}

impl Drop for Job {
    /// The thread runs our code: it must end before the host may unload the library. Cancelling
    /// kills the CLI or drops the request, so this is short.
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[derive(Default)]
pub struct Assistant {
    pub log: Vec<Item>,
    /// Goes with the next message.
    pub attached: Option<Arc<CaptureResult>>,
    /// Which of the attached capture's tracks go along (all, until the user unticks some).
    pub include: Vec<bool>,
    job: Option<Job>,
    /// Helper threads (login check, keychain) and the settings sheet's status line.
    helpers: Vec<JoinHandle<()>>,
    connection: Arc<Mutex<Connection>>,
    /// The newest helper's; a newer one cancels it.
    probe: Cancel,
}

/// The chosen provider, as the settings sheet shows it.
#[derive(Default, Clone)]
pub struct Connection {
    pub status: String,
    /// Empty = not (yet) known: the model is typed instead.
    pub models: Vec<Model>,
}

impl Drop for Assistant {
    fn drop(&mut self) {
        self.job = None;
        self.probe.cancel();
        for t in self.helpers.drain(..) {
            let _ = t.join();
        }
    }
}

impl Assistant {
    pub fn capture_done(&mut self, result: Arc<CaptureResult>) {
        self.log.push(Item::Capture(result.clone()));
        self.include = vec![true; result.tracks.len()];
        self.attached = Some(result);
    }

    /// Ticks or unticks a track of the attached capture. The last ticked one stays (Detach
    /// drops the whole capture).
    pub fn toggle_track(&mut self, index: usize) {
        let ticked = self.include.iter().filter(|t| **t).count();
        if let Some(t) = self.include.get_mut(index)
            && (!*t || ticked > 1)
        {
            *t = !*t;
        }
    }

    /// Starts a turn, in a new conversation if `fresh` (an attached capture goes along).
    /// False: nothing was sent (why is in the log), keep the draft.
    pub fn send(&mut self, ai: &Ai, text: String, current: Option<(String, String)>, fresh: bool) -> bool {
        if self.job.is_some() {
            return false;
        }
        if ai.provider == Provider::Off {
            self.log.push(Item::Error("No AI is connected. Pick one in Settings.".into()));
            return false;
        }
        if fresh && !self.history().is_empty() {
            self.log.push(Item::NewChat);
        }
        let history = self.history();
        let capture = self.attached.take().map(|c| Arc::new(c.only(&self.include)));
        let turn = Turn {
            root: patches_root(),
            current,
            history,
            text: text.clone(),
            capture: capture.as_ref().map(|c| c.llm_json()),
        };
        self.log.push(Item::User { text, capture });

        let (cancel, state, ai) = (Cancel::default(), Arc::new(Mutex::new(JobState::default())), ai.clone());
        let (c, s) = (cancel.clone(), state.clone());
        let thread = std::thread::spawn(move || {
            let work = || {
                let backend = backend(&ai).map_err(Error::Failed)?;
                let ask = |a: llm::Asking| {
                    s.lock().unwrap().asking = Some((a.reply.to_string(), a.questions.to_vec()));
                    loop {
                        if c.is_cancelled() {
                            return Err(Error::Cancelled);
                        }
                        if let Some(picks) = s.lock().unwrap().picks.take() {
                            return Ok(picks);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(30));
                    }
                };
                llm::run(&turn, &*backend, &c, &|p| s.lock().unwrap().progress = Some(p), &ask)
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
                .unwrap_or_else(|_| Err(Error::Failed("Something went wrong inside the plugin; nothing changed.".into())));
            s.lock().unwrap().done = Some(result);
        });
        self.job = Some(Job { cancel, state, thread: Some(thread), started: Instant::now(), open: None });
        true
    }

    pub fn cancel(&mut self) {
        if let Some(j) = &self.job {
            j.cancel.cancel();
        }
    }

    /// The finished turn's result, once. Posts the model's questions as they come.
    pub fn poll(&mut self) -> Option<Result<Outcome, Error>> {
        let j = self.job.as_mut()?;
        let mut state = j.state.lock().unwrap();
        if let Some((reply, questions)) = state.asking.take() {
            j.open = Some(self.log.len());
            self.log.push(Item::Ask(Ask { reply, questions, picks: None }));
        }
        let done = state.done.take()?;
        drop(state);
        self.job = None;
        Some(done)
    }

    /// The log index of the questions the turn waits on.
    pub fn open_question(&self) -> Option<usize> {
        self.job.as_ref()?.open
    }

    /// Answers the open questions at `index`; the turn goes on.
    pub fn answer(&mut self, index: usize, picks: Vec<Pick>) {
        let Some(j) = self.job.as_mut().filter(|j| j.open == Some(index)) else { return };
        j.open = None;
        j.started = Instant::now();
        let mut state = j.state.lock().unwrap();
        state.progress = Some(Progress::Thinking);
        state.picks = Some(picks.clone());
        drop(state);
        if let Some(Item::Ask(a)) = self.log.get_mut(index) {
            a.picks = Some(picks);
        }
    }

    /// What the running turn is doing.
    pub fn activity(&self) -> Option<String> {
        let j = self.job.as_ref()?;
        let what = if j.cancel.is_cancelled() {
            "Cancelling…".to_string()
        } else if self.open_question().is_some() {
            return Some("Waiting for your answer…".into());
        } else {
            match j.state.lock().unwrap().progress {
                Some(Progress::Checking) => "Checking the patch…".into(),
                Some(Progress::Repairing(n)) => format!("Fixing errors ({n} of 2)…"),
                _ => "Thinking…".into(),
            }
        };
        Some(format!("{what} {} s", j.started.elapsed().as_secs()))
    }

    /// The conversation for the model. Patch sources aren't repeated: each turn sends them fresh.
    fn history(&self) -> Vec<Message> {
        let mut out: Vec<Message> = Vec::new();
        let start = self.log.iter().rposition(|i| matches!(i, Item::NewChat)).map_or(0, |i| i + 1);
        for item in &self.log[start..] {
            let (role, text) = match item {
                Item::User { text, .. } => (Role::User, text.clone()),
                Item::Reply(text) => (Role::Assistant, text.clone()),
                Item::Change(c) => {
                    let what = if c.applied.is_new { "created" } else { "changed" };
                    let undone = if c.undone { "; the user undid this" } else { "" };
                    (Role::Assistant, format!("[{what} patch `{}`{undone}]", c.applied.folder))
                }
                Item::Ask(a) => {
                    push(&mut out, Role::Assistant, llm::asked(&a.questions));
                    match &a.picks {
                        Some(picks) => (Role::User, llm::answers(&a.questions, picks)),
                        None => continue,
                    }
                }
                Item::Capture(_) | Item::Error(_) | Item::NewChat => continue,
            };
            push(&mut out, role, text);
        }
        out
    }

    // ---- settings -------------------------------------------------------------------------------

    pub fn connection(&self) -> Connection {
        self.connection.lock().unwrap().clone()
    }

    /// Finds out whether the chosen provider is ready and which models it has.
    pub fn probe(&mut self, ai: &Ai) {
        let ai = ai.clone();
        self.helper(move |cancel| connect(&ai, cancel));
    }

    /// Saves (or, if empty, removes) the key for the API address, then connects with it.
    pub fn save_key(&mut self, ai: &Ai, key: String) {
        let ai = ai.clone();
        self.helper(move |cancel| match write_key(&ai.base_url, key.trim()) {
            Ok(()) => connect(&ai, cancel),
            Err(status) => Connection { status, models: Vec::new() },
        });
    }

    /// The address changed: what we know is about another one.
    pub fn forget_connection(&mut self) {
        self.probe.cancel();
        *self.connection.lock().unwrap() = Connection { status: "Enter connects".into(), models: Vec::new() };
    }

    fn helper(&mut self, f: impl FnOnce(&Cancel) -> Connection + Send + 'static) {
        self.helpers.retain(|t| !t.is_finished());
        self.probe.cancel();
        self.probe = Cancel::default();
        let (cancel, connection) = (self.probe.clone(), self.connection.clone());
        *connection.lock().unwrap() = Connection { status: "connecting…".into(), models: Vec::new() };
        self.helpers.push(std::thread::spawn(move || {
            let found = f(&cancel);
            let mut connection = connection.lock().unwrap();
            // Superseded: the result is about other settings.
            if !cancel.is_cancelled() {
                *connection = found;
            }
        }));
    }
}

/// Joins messages in a row from the same side.
fn push(out: &mut Vec<Message>, role: Role, text: String) {
    match out.last_mut().filter(|m| m.role == role) {
        Some(m) => m.text += &format!("\n\n{text}"),
        None => out.push(Message { role, text }),
    }
}

fn connect(ai: &Ai, cancel: &Cancel) -> Connection {
    let only = |status: &str| Connection { status: status.into(), models: Vec::new() };
    let ready = match ai.provider {
        Provider::Off => return only(""),
        Provider::Claude => match claude(ai) {
            None => return only("Claude Code isn't installed (or not found)"),
            Some(c) if !c.logged_in(cancel) => return only("Claude Code found, not logged in: run `claude` in a terminal"),
            Some(_) => "Claude Code found, logged in",
        },
        Provider::Api => match read_key(&ai.base_url) {
            Ok(k) if k.is_empty() && !ai.base_url.starts_with("http://") => return only("no key saved for this address"),
            _ => "connected",
        },
    };
    match backend(ai).map_err(Error::Failed).and_then(|b| b.models(cancel)) {
        Ok(models) => Connection { status: format!("{ready} · {} models", models.len()), models },
        Err(Error::Cancelled) => only(""),
        Err(Error::Failed(e)) if ai.provider == Provider::Claude => only(&format!("{ready}; {e}")),
        Err(Error::Failed(e)) => only(&e),
    }
}

fn claude(ai: &Ai) -> Option<ClaudeCli> {
    let dir = ai.claude_config_dir.trim();
    Some(ClaudeCli { bin: llm::find_claude()?, model: ai.claude_model.trim().into(), config_dir: (!dir.is_empty()).then(|| dir.into()) })
}

fn backend(ai: &Ai) -> Result<Box<dyn Backend>, String> {
    match ai.provider {
        Provider::Off => Err("No AI is connected.".into()),
        Provider::Claude => Ok(Box::new(claude(ai).ok_or("Claude Code isn't installed (or not found).")?)),
        Provider::Api => {
            let key = read_key(&ai.base_url);
            // A local server needs no key, so a missing keychain doesn't matter there.
            let key = if ai.base_url.starts_with("http://") { key.unwrap_or_default() } else { key? };
            Ok(Box::new(OpenAiCompat { base_url: ai.base_url.clone(), model: ai.api_model.clone(), key }))
        }
    }
}

/// Keys are saved per address, so changing it never sends a key elsewhere.
fn entry(base_url: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYCHAIN_SERVICE, base_url.trim().trim_end_matches('/')).map_err(|e| format!("keychain: {e}"))
}

fn read_key(base_url: &str) -> Result<String, String> {
    match entry(base_url)?.get_password() {
        Ok(k) => Ok(k),
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(e) => Err(format!("keychain: {e}")),
    }
}

fn write_key(base_url: &str, key: &str) -> Result<(), String> {
    let e = entry(base_url)?;
    let r = if key.is_empty() { e.delete_credential() } else { e.set_password(key) };
    match r {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("keychain: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_chat_hides_what_came_before() {
        let user = |t: &str| Item::User { text: t.into(), capture: None };
        let mut a = Assistant::default();
        a.log.extend([user("old"), Item::Reply("old".into())]);
        assert_eq!(a.history().len(), 2);
        a.log.push(Item::NewChat);
        assert!(a.history().is_empty());
        a.log.push(user("new"));
        assert_eq!(a.history()[0].text, "new");
        // Nothing sent (AI off): no new chat either.
        assert!(!a.send(&Ai::default(), "x".into(), None, true));
        assert_eq!(a.history()[0].text, "new");
    }

    #[test]
    fn questions_and_answers_go_into_the_history() {
        let q = Question {
            header: "Tone".into(),
            question: "Darker or more saturated?".into(),
            multi: false,
            options: ["Darker", "Saturated"].map(|l| llm::Choice { label: l.into(), description: String::new() }).to_vec(),
        };
        let mut a = Assistant::default();
        a.log.push(Item::User { text: "make it warmer".into(), capture: None });
        a.log.push(Item::Ask(Ask { reply: String::new(), questions: vec![q.clone()], picks: None }));
        // Not answered (the turn was cancelled): only the question.
        let h = a.history();
        assert_eq!(h.len(), 2);
        assert!(h[1].text.contains("Darker / Saturated"));
        a.log[1] = Item::Ask(Ask { reply: String::new(), questions: vec![q], picks: Some(vec![Pick { labels: vec!["Darker".into()], other: String::new(), ..Pick::default() }]) });
        a.log.push(Item::Reply("done".into()));
        let h = a.history();
        assert_eq!(h.iter().map(|m| m.role).collect::<Vec<_>>(), [Role::User, Role::Assistant, Role::User, Role::Assistant]);
        assert!(h[2].text.contains("Darker"));
        // Answering without a waiting turn does nothing.
        a.answer(1, vec![]);
        assert_eq!(a.open_question(), None);
    }
}
