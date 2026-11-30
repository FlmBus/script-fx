//! One chat turn: ask, stage, check, feed errors back (at most [`REPAIRS`] times). The model may
//! first ask the user questions (at most [`ASKS`] rounds); their answers continue the same turn.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::{Backend, Cancel, Error, Message, Proposal, Request, Role, check, failed, prompt, workspace};
use prompt::{Action, Pick, Question};

const REPAIRS: usize = 2;
/// Rounds of questions per message.
const ASKS: usize = 2;
/// Earlier messages that go along.
const HISTORY: usize = 20;

pub struct Turn {
    pub root: PathBuf,
    /// The loaded patch's folder and its current values as text.
    pub current: Option<(String, String)>,
    pub history: Vec<Message>,
    pub text: String,
    /// Analysis JSON.
    pub capture: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    Thinking,
    Checking,
    Repairing(usize),
}

#[derive(Debug)]
pub struct Outcome {
    pub reply: String,
    pub proposal: Option<Proposal>,
}

/// The model's questions: the reply line above them and the questions.
pub struct Asking<'a> {
    pub reply: &'a str,
    pub questions: &'a [Question],
}

enum Step {
    Done(Outcome),
    Ask(String, Vec<Question>),
    Problems(Vec<String>),
}

/// `ask` shows the questions and blocks until the user answers (one [`Pick`] per question) or
/// the turn is cancelled.
pub fn run(
    turn: &Turn,
    backend: &dyn Backend,
    cancel: &Cancel,
    progress: &dyn Fn(Progress),
    ask: &dyn Fn(Asking) -> Result<Vec<Pick>, Error>,
) -> Result<Outcome, Error> {
    let sources = turn.current.as_ref().map(|(folder, _)| workspace::read_luau(&turn.root.join(folder)));
    let current = turn.current.as_ref().zip(sources.as_ref()).map(|((f, v), s)| (f.as_str(), s, v.as_str()));
    let mut messages: Vec<Message> = turn.history[turn.history.len().saturating_sub(HISTORY)..].to_vec();
    messages.push(Message { role: Role::User, text: prompt::user(&turn.text, current, turn.capture.as_deref()) });
    let mut req = Request { system: prompt::system(), messages, schema: prompt::schema() };

    let (mut repairs, mut asks) = (0, 0);
    loop {
        progress(if repairs == 0 { Progress::Thinking } else { Progress::Repairing(repairs) });
        let text = backend.complete(&req, cancel)?;
        let last = repairs == REPAIRS;
        let step = evaluate(turn, &text, cancel, last, &|| progress(Progress::Checking));
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let problems = match step {
            Step::Done(outcome) => return Ok(outcome),
            Step::Ask(_, _) if asks == ASKS => vec![format!("you already asked {ASKS} times for this message: decide yourself, don't ask again")],
            Step::Ask(reply, questions) => {
                let picks = ask(Asking { reply: &reply, questions: &questions })?;
                // Explaining a question the user didn't understand isn't a new round.
                if !prompt::clarifying(&picks) {
                    asks += 1;
                }
                req.messages.push(Message { role: Role::Assistant, text });
                req.messages.push(Message { role: Role::User, text: prompt::answers(&questions, &picks) });
                continue;
            }
            Step::Problems(p) => p,
        };
        if last {
            return Err(failed(format!("The model's patch still has errors after {REPAIRS} repairs, so nothing changed:\n\n{}", problems.join("\n"))));
        }
        repairs += 1;
        req.messages.push(Message { role: Role::Assistant, text });
        req.messages.push(Message { role: Role::User, text: prompt::repair(&problems) });
    }
}

/// `last`: no repair left, so accept a patch that runs but has type errors.
fn evaluate(turn: &Turn, text: &str, cancel: &Cancel, last: bool, checking: &dyn Fn()) -> Step {
    match changes(turn, text, cancel, last, checking) {
        Ok(step) => step,
        Err(p) => Step::Problems(p),
    }
}

fn changes(turn: &Turn, text: &str, cancel: &Cancel, last: bool, checking: &dyn Fn()) -> Result<Step, Vec<String>> {
    let a = prompt::parse(text).map_err(|e| vec![e])?;
    let (folder, is_new) = match a.action {
        Action::None => return Ok(Step::Done(Outcome { reply: a.reply, proposal: None })),
        Action::Ask => {
            prompt::valid_questions(&a.questions).map_err(|e| vec![e])?;
            return Ok(Step::Ask(a.reply, a.questions));
        }
        Action::Create => (workspace::new_folder(&turn.root, &a.name), true),
        Action::Edit => match &turn.current {
            Some((f, _)) => (f.clone(), false),
            None => return Err(vec!["no patch is loaded: use action \"create\"".into()]),
        },
    };
    let mut files: BTreeMap<String, Option<String>> = a.delete.into_iter().map(|p| (p, None)).collect();
    files.extend(a.files.into_iter().map(|f| (f.path, Some(f.content))));
    if files.is_empty() {
        return Err(vec!["the action changes the patch, but there are no files".into()]);
    }
    workspace::valid_files(&files).map_err(|e| vec![e])?;
    checking();
    let staged = workspace::Staged::new(&turn.root, &folder, is_new, &files).map_err(|e| vec![format!("writing the files failed: {}", e.kind())])?;
    let mut found = check::check(&staged.dir, cancel);
    if found.errors.is_empty() && (last || found.types.is_empty()) {
        return Ok(Step::Done(Outcome { reply: a.reply, proposal: Some(Proposal { folder, is_new, files }) }));
    }
    found.errors.append(&mut found.types);
    Err(found.errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Answers from a script and records what it was asked.
    struct Fake(Mutex<Vec<String>>, Mutex<Vec<String>>);
    impl Backend for Fake {
        fn complete(&self, req: &Request, _: &Cancel) -> Result<String, Error> {
            self.1.lock().unwrap().push(req.messages.last().unwrap().text.clone());
            Ok(self.0.lock().unwrap().remove(0))
        }
        fn models(&self, _: &Cancel) -> Result<Vec<crate::Model>, Error> {
            Ok(vec![])
        }
    }

    fn answer(code: &str) -> String {
        serde_json::json!({ "reply": "ok", "action": "create", "name": "T",
            "files": [{ "path": "init.luau", "content": code }], "delete": [] })
        .to_string()
    }

    fn turn() -> Turn {
        Turn { root: std::env::temp_dir().join("llm-turn-none"), current: None, history: vec![], text: "x".into(), capture: None }
    }

    fn go(answers: Vec<String>) -> (Result<Outcome, Error>, Vec<String>) {
        let f = Fake(Mutex::new(answers), Mutex::default());
        let r = run(&turn(), &f, &Cancel::default(), &|_| {}, &|_| panic!("asked"));
        (r, f.1.into_inner().unwrap())
    }

    fn question(options: &[&str]) -> serde_json::Value {
        let options: Vec<_> = options.iter().map(|l| serde_json::json!({ "label": l, "description": "" })).collect();
        serde_json::json!({ "header": "Tone", "question": "Darker or more saturated?", "multi": false, "options": options })
    }

    fn ask(questions: Vec<serde_json::Value>) -> String {
        serde_json::json!({ "reply": "One thing first.", "action": "ask", "name": "", "files": [], "delete": [], "questions": questions })
            .to_string()
    }

    const GOOD: &str = r#"return Patch.new("T", { chain = Chain.new({ Blocks.Gain.new("g", { db = -3 }) }) })"#;
    const BAD: &str = r#"return Patch.new("T", { chain = Chain.new({ Blocks.Gain.new("g", { dbb = -3 }) }) })"#;

    #[test]
    fn repairs_with_the_loader_error() {
        let (r, asked) = go(vec![answer(BAD), format!("Here:\n```json\n{}\n```", answer(GOOD))]);
        let p = r.unwrap().proposal.unwrap();
        assert!(p.is_new && p.folder == "t");
        assert!(asked[1].contains("dbb"), "{}", asked[1]);
        assert!(!asked[1].contains("staging"), "leaks a path: {}", asked[1]);
    }

    #[test]
    fn gives_up_and_rejects_escapes() {
        assert!(matches!(go(vec![answer(BAD); 3]).0, Err(Error::Failed(_))));
        let (r, asked) = go(vec![answer(GOOD).replace("init.luau", "../init.luau"), answer(GOOD)]);
        assert!(r.is_ok() && asked[1].contains("../init.luau"));
    }

    #[test]
    fn edit_needs_a_patch() {
        let (r, asked) = go(vec![answer(GOOD).replace("create", "edit"), answer(GOOD)]);
        assert!(r.is_ok() && asked[1].contains("no patch is loaded"));
    }

    #[test]
    fn asks_and_continues_the_same_turn() {
        let f = Fake(Mutex::new(vec![ask(vec![question(&["Darker", "Saturated"])]), answer(GOOD)]), Mutex::default());
        let seen = Mutex::new(Vec::new());
        let r = run(&turn(), &f, &Cancel::default(), &|_| {}, &|a| {
            seen.lock().unwrap().push((a.reply.to_string(), a.questions[0].options.len()));
            Ok(vec![Pick { labels: vec!["Darker".into()], other: "a bit".into(), ..Pick::default() }])
        });
        assert!(r.unwrap().proposal.is_some());
        assert_eq!(seen.into_inner().unwrap(), [("One thing first.".to_string(), 2)]);
        let asked = f.1.into_inner().unwrap();
        assert!(asked[1].contains("Darker") && asked[1].contains("a bit"), "{}", asked[1]);
    }

    #[test]
    fn caps_rounds_and_checks_questions() {
        let q = || ask(vec![question(&["A", "B"])]);
        let f = Fake(Mutex::new(vec![q(), q(), q(), answer(GOOD)]), Mutex::default());
        let n = Mutex::new(0);
        let r = run(&turn(), &f, &Cancel::default(), &|_| {}, &|_| {
            *n.lock().unwrap() += 1;
            Ok(vec![Pick::default()])
        });
        assert!(r.is_ok() && *n.lock().unwrap() == ASKS);
        assert!(f.1.into_inner().unwrap()[3].contains("don't ask again"));
        // One option only: sent back as a problem, never shown.
        let (r, asked) = go(vec![ask(vec![question(&["A"])]), answer(GOOD)]);
        assert!(r.is_ok() && asked[1].contains("2 to 4 options"));
    }

    #[test]
    fn clarifying_asks_again_without_using_a_round() {
        let q = || ask(vec![question(&["A", "B"])]);
        let f = Fake(Mutex::new(vec![q(), q(), q(), answer(GOOD)]), Mutex::default());
        let n = Mutex::new(0);
        let r = run(&turn(), &f, &Cancel::default(), &|_| {}, &|_| {
            let mut n = n.lock().unwrap();
            *n += 1;
            // First round: "needs clarification"; the next two are real answers.
            Ok(vec![Pick { clarify: *n == 1, ..Pick::default() }])
        });
        assert!(r.is_ok() && *n.lock().unwrap() == 3);
        let sent = f.1.into_inner().unwrap();
        assert!(sent[1].contains("needs clarification") && sent[1].contains("explain"), "{}", sent[1]);
        assert!(!sent[3].contains("don't ask again"), "{}", sent[3]);
    }

    #[test]
    fn cancel_while_asking() {
        let f = Fake(Mutex::new(vec![ask(vec![question(&["A", "B"])])]), Mutex::default());
        let r = run(&turn(), &f, &Cancel::default(), &|_| {}, &|_| Err(Error::Cancelled));
        assert_eq!(r.unwrap_err(), Error::Cancelled);
    }
}
