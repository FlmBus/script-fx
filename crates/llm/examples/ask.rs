//! One turn through the claude CLI, without applying it:
//! cargo run -p llm --example ask -- <patches root> <patch folder or -> "<message>" [model]
//! Questions are asked here: type option numbers ("1 3"), your own words, or "?" if the question is unclear.
use llm::{Asking, Cancel, ClaudeCli, Error, Pick, Turn, find_claude, run};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let turn = Turn {
        root: a[0].clone().into(),
        current: (a[1] != "-").then(|| (a[1].clone(), "(defaults)".into())),
        history: vec![],
        text: a[2].clone(),
        capture: None,
    };
    let backend = ClaudeCli { bin: find_claude().expect("claude not found"), model: a.get(3).cloned().unwrap_or_default(), config_dir: None };
    let t = std::time::Instant::now();
    match run(&turn, &backend, &Cancel::default(), &|p| eprintln!("{:5.1} s {p:?}", t.elapsed().as_secs_f32()), &ask) {
        Ok(o) => {
            println!("{}\n", o.reply);
            for (path, text) in o.proposal.iter().flat_map(|p| &p.files) {
                println!("--- {path}\n{}", text.as_deref().unwrap_or("(deleted)"));
            }
        }
        Err(e) => println!("{e:?}"),
    }
}

fn ask(a: Asking) -> Result<Vec<Pick>, Error> {
    println!("{}", a.reply);
    let mut picks = Vec::new();
    for q in a.questions {
        println!("\n[{}] {}{}", q.header, q.question, if q.multi { " (several)" } else { "" });
        for (i, o) in q.options.iter().enumerate() {
            println!("  {}. {} — {}", i + 1, o.label, o.description);
        }
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).map_err(|e| Error::Failed(e.to_string()))?;
        let nums: Option<Vec<usize>> = line.split_whitespace().map(|w| w.parse().ok()).collect();
        if line.trim() == "?" {
            picks.push(Pick { clarify: true, ..Pick::default() });
            continue;
        }
        picks.push(match nums.filter(|n| !n.is_empty()) {
            Some(n) => Pick { labels: n.iter().filter_map(|i| q.options.get(i.wrapping_sub(1))).map(|o| o.label.clone()).collect(), other: String::new(), ..Pick::default() },
            None => Pick { labels: vec![], other: line.trim().into(), ..Pick::default() },
        });
    }
    Ok(picks)
}
