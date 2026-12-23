mod context;
mod provider;
mod ui;

use provider::Provider;
use std::process::ExitCode;
use std::time::{Duration, Instant};

const HELP: &str = "\
forfuckssake: corrects your last shell command with a very fast LLM

Setup (add to your shell's startup file):
  zsh   eval \"$(command ffs init zsh)\"
  bash  eval \"$(command ffs init bash)\"
  fish  command ffs init fish | source

Usage:
  ffs                     suggest a fix for the last command; Enter runs it
  ffs bench               time each provider you have a key for
  ffs init zsh|bash|fish  print the shell integration

Environment:
  OPENROUTER_API_KEY, ANTHROPIC_API_KEY, OPENAI_API_KEY
                  the first one set, in this order, is used
  FFS_PROVIDER   openrouter, anthropic or openai
  FFS_MODEL      use this model instead of the provider's default
  FFS_NO_OUTPUT  set to 1 to never send terminal output
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["init", "zsh"] => print(include_str!("../shell/init.zsh")),
        ["init", "bash"] => print(include_str!("../shell/init.bash")),
        ["init", "fish"] => print(include_str!("../shell/init.fish")),
        ["-h" | "--help" | "help"] => print(HELP),
        ["-V" | "--version"] => print(concat!("ffs ", env!("CARGO_PKG_VERSION"), "\n")),
        ["bench"] => bench(),
        ["suggest", status, command] => suggest(status, command),
        [] => Err("shell integration isn't loaded. Run `ffs --help` for setup.".into()),
        _ => Err("unknown arguments. Run `ffs --help`.".into()),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("ffs: {e}");
            ExitCode::FAILURE
        }
    }
}

fn print(text: &str) -> Result<bool, String> {
    print!("{text}");
    Ok(true)
}

fn suggest(status: &str, command: &str) -> Result<bool, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("no previous command to fix".into());
    }
    let provider = Provider::from_env()?;
    let start = Instant::now();
    ui::waiting();
    let answer = provider.complete(&context::prompt(command, status));
    ui::clear_line();
    let fix = provider::clean(&answer?)?;
    if fix == command {
        return Err("no better command found".into());
    }
    if !ui::confirm(&fix, start.elapsed())? {
        return Ok(false);
    }
    println!("{fix}");
    Ok(true)
}

fn bench() -> Result<bool, String> {
    let providers = Provider::all_from_env();
    if providers.is_empty() {
        return Err(provider::NO_KEY.into());
    }
    let prompt = "Command: git psuh origin mian\nExit status: 1\n\
                  Git branches (* is current):\n* main -> origin/main";
    for provider in providers {
        let mut times: Vec<Duration> = Vec::new();
        let mut answer = String::new();
        let mut error = None;
        for _ in 0..5 {
            let start = Instant::now();
            // A fresh connection each time, because every real `ffs` opens one.
            match provider.complete(prompt).and_then(|a| provider::clean(&a)) {
                Ok(a) => {
                    times.push(start.elapsed());
                    answer = a;
                }
                Err(e) => {
                    error = Some(e);
                    break;
                }
            }
        }
        let label = format!("{} {}", provider.name(), provider.model);
        if let Some(e) = error {
            println!("{label:<42} failed: {e}");
            continue;
        }
        times.sort();
        println!(
            "{label:<42} median {:>5} ms   fastest {:>5} ms   {answer}",
            times[times.len() / 2].as_millis(),
            times[0].as_millis()
        );
    }
    Ok(true)
}
