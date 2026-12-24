mod context;
mod keys;
mod provider;
mod ui;

use provider::{KINDS, Kind, Provider};
use std::io::{IsTerminal, Read};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const HELP: &str = "\
forfuckssake: corrects your last shell command with a very fast LLM

Setup:
  ffs key (or ffs ollama MODEL), then add this to your shell's startup file:
  zsh   eval \"$(command ffs init zsh)\"
  bash  eval \"$(command ffs init bash)\"
  fish  command ffs init fish | source

Usage:
  ffs                     suggest a fix for the last command; Enter runs it
  ffs key                 save an API key; the provider is recognised from it
  ffs key PROVIDER        save a key for openrouter, anthropic or openai
  ffs key list            show which keys are set
  ffs key remove PROVIDER
  ffs ollama MODEL        use a local Ollama model; undo with ffs key remove ollama
  ffs bench               time each provider you have set up
  ffs init zsh|bash|fish  print the shell integration

Environment:
  OPENROUTER_API_KEY, ANTHROPIC_API_KEY, OPENAI_API_KEY
                 used when no key is saved
  FFS_PROVIDER   ollama, openrouter, anthropic or openai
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
        ["key"] => save_key(None),
        ["key", "list"] => list_keys(),
        ["key", "remove", name] => remove_key(name),
        ["key", name] => save_key(Some(name)),
        ["ollama", model] => use_ollama(model),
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
    let provider = Provider::choose()?;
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

fn use_ollama(model: &str) -> Result<bool, String> {
    if model.is_empty() || !model.chars().all(|c| c.is_ascii_graphic()) {
        return Err("that isn't a model name. `ollama list` shows yours".into());
    }
    let path = keys::path()?;
    let mut keys = keys::load(&path)?;
    keys.insert(Kind::Ollama.name().into(), model.into());
    keys::save(&path, &keys)?;
    println!("ffs will now use {model} in Ollama");
    Ok(true)
}

fn parse_kind(name: &str) -> Result<Kind, String> {
    Kind::parse(name).ok_or_else(|| {
        // The argument may be a key, so it isn't repeated here.
        "expected ollama, openrouter, anthropic or openai. Run `ffs key` on its own to enter a key"
            .into()
    })
}

fn save_key(provider: Option<&str>) -> Result<bool, String> {
    let kind = provider.map(parse_kind).transpose()?;
    if kind == Some(Kind::Ollama) {
        return Err("Ollama needs no key. Run `ffs ollama MODEL`".into());
    }
    let path = keys::path()?;
    let mut keys = keys::load(&path)?;
    let input = if std::io::stdin().is_terminal() {
        match ui::read_secret("Paste your API key (it stays hidden), then press Enter: ")? {
            Some(input) => input,
            None => return Ok(false),
        }
    } else {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .map_err(|e| format!("can't read the key: {e}"))?;
        input
    };
    let key = input.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err("that isn't an API key, so nothing was saved".into());
    }
    let kind = kind.or_else(|| Kind::of_key(key)).ok_or(
        "can't tell which provider that key is for. \
         Run `ffs key openrouter`, `ffs key anthropic` or `ffs key openai`",
    )?;
    keys.insert(kind.name().into(), key.into());
    keys::save(&path, &keys)?;
    println!("Saved your {} key in {}", kind.name(), path.display());
    Ok(true)
}

fn remove_key(name: &str) -> Result<bool, String> {
    let kind = parse_kind(name)?;
    let path = keys::path()?;
    let mut keys = keys::load(&path)?;
    if keys.remove(kind.name()).is_none() {
        return Err(format!("nothing is saved for {}", kind.name()));
    }
    keys::save(&path, &keys)?;
    println!("Removed your {} setting", kind.name());
    Ok(true)
}

fn list_keys() -> Result<bool, String> {
    let keys = keys::load(&keys::path()?)?;
    for kind in KINDS {
        let source = match kind.saved_key(&keys) {
            Some(model) if kind == Kind::Ollama => model,
            Some(_) => "saved".into(),
            None if kind.env_key().is_some() => "from the environment".into(),
            None => "not set".into(),
        };
        println!("{:<12}{source}", kind.name());
    }
    Ok(true)
}

fn bench() -> Result<bool, String> {
    let providers = Provider::all()?;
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
