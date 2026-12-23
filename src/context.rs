use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Gathering context must never hold up the suggestion for longer than this.
const LIMIT: Duration = Duration::from_millis(150);
const MAX_FILES: usize = 80;
const MAX_OUTPUT_LINES: usize = 40;
const MAX_OUTPUT_CHARS: usize = 4000;

pub fn prompt(command: &str, status: &str) -> String {
    let output = in_background({
        let command = command.to_string();
        move || terminal_output(&command)
    });
    let branches = in_background(git_branches);
    let programs = in_background({
        let command = command.to_string();
        move || similar_programs(&command)
    });

    let mut prompt = format!(
        "Command: {command}\nExit status: {status}\nOS: {}\n",
        env::consts::OS
    );
    if let Ok(dir) = env::current_dir() {
        prompt += &format!("Directory: {}\n", dir.display());
    }
    let sections = [
        ("Output", output.recv_timeout(LIMIT).ok().flatten()),
        (
            "Similar installed programs",
            programs.recv_timeout(LIMIT).ok().flatten(),
        ),
        (
            "Git branches (* is current)",
            branches.recv_timeout(LIMIT).ok().flatten(),
        ),
        ("Files here", files()),
    ];
    for (title, body) in sections {
        if let Some(body) = body {
            prompt += &format!("\n{title}:\n{body}\n");
        }
    }
    prompt
}

fn in_background<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || tx.send(f()));
    rx
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// Reads the error from the terminal itself, so the command is never run again.
fn terminal_output(command: &str) -> Option<String> {
    if env::var("FFS_NO_OUTPUT").is_ok_and(|v| v == "1") {
        return None;
    }
    let screen = if let Ok(pane) = env::var("TMUX_PANE") {
        run(
            "tmux",
            &["capture-pane", "-p", "-J", "-S", "-200", "-t", &pane],
        )
    } else if let Ok(block) = env::var("REX_BLOCK") {
        run(
            "rex",
            &[
                "capture",
                "--trim",
                "--unwrap",
                "--autostart=false",
                "-b",
                &block,
            ],
        )
    } else {
        None
    }?;
    output_of(command, &screen)
}

/// The lines between the last time `command` was typed and the prompt where `ffs` was typed.
fn output_of(command: &str, screen: &str) -> Option<String> {
    let mut lines: Vec<&str> = screen.lines().map(str::trim_end).collect();
    // The waiting indicator may already be on screen.
    while lines.last().is_some_and(|l| l.is_empty() || *l == "…") {
        lines.pop();
    }
    if lines.last().is_some_and(|l| l.ends_with("ffs")) {
        lines.pop();
    }
    let typed = lines.iter().rposition(|l| l.ends_with(command))?;
    let output = &lines[typed + 1..];
    let output = output[output.len().saturating_sub(MAX_OUTPUT_LINES)..].join("\n");
    let output = output.trim();
    let skip = output.chars().count().saturating_sub(MAX_OUTPUT_CHARS);
    (!output.is_empty()).then(|| output.chars().skip(skip).collect())
}

fn git_branches() -> Option<String> {
    run(
        "git",
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--count=30",
            "--format=%(HEAD) %(refname:short)%(if)%(upstream)%(then) -> %(upstream:short)%(else) (no upstream)%(end)",
            "refs/heads",
        ],
    )
}

fn files() -> Option<String> {
    let mut names: Vec<String> = fs::read_dir(".")
        .ok()?
        .flatten()
        .take(2000)
        .map(|e| {
            let slash = if e.file_type().is_ok_and(|t| t.is_dir()) {
                "/"
            } else {
                ""
            };
            format!("{}{slash}", e.file_name().to_string_lossy())
        })
        .collect();
    names.sort();
    names.truncate(MAX_FILES);
    (!names.is_empty()).then(|| names.join("\n"))
}

fn similar_programs(command: &str) -> Option<String> {
    let typed = command
        .split_whitespace()
        .find(|w| *w != "sudo" && !w.contains('='))?;
    let allowed = if typed.chars().count() <= 3 { 1 } else { 2 };
    let path = env::var_os("PATH")?;
    let mut found = BTreeSet::new();
    for dir in env::split_paths(&path) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let distance = distance(typed, &name);
            if distance <= allowed
                && distance < typed.chars().count()
                && fs::metadata(entry.path()).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
            {
                found.insert((distance, name));
            }
        }
    }
    let names: Vec<String> = found.into_iter().take(10).map(|(_, n)| n).collect();
    (!names.is_empty()).then(|| names.join(" "))
}

/// Edit distance that counts swapping two neighbouring letters as one edit.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 2 {
        return usize::MAX;
    }
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            if i == 0 || j == 0 {
                d[i][j] = i + j;
                continue;
            }
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_counts_edits() {
        assert_eq!(distance("gti", "git"), 1);
        assert_eq!(distance("crago", "cargo"), 1);
        assert_eq!(distance("ls", "ls"), 0);
        assert_eq!(distance("ls", "kubectl"), usize::MAX);
    }

    #[test]
    fn output_is_only_from_the_last_run() {
        let screen =
            "% cat secret\nhunter2\n% git psuh\nold\n% git psuh\ngit: not a command\n% ffs\n…\n\n";
        assert_eq!(output_of("git psuh", screen).unwrap(), "git: not a command");
    }

    #[test]
    fn nothing_is_sent_when_the_command_is_not_on_screen() {
        assert_eq!(output_of("git psuh", "% cat secret\nhunter2\n% ffs"), None);
    }
}
