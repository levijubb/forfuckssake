# forfuckssake

[![CI](https://github.com/levijubb/forfuckssake/actions/workflows/ci.yml/badge.svg)](https://github.com/levijubb/forfuckssake/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A project inspired by [thefuck](https://github.com/nvbn/thefuck).

Mistyped a command? Type `ffs`. A very fast LLM works out what you meant, in as little as 428 ms.

A typo, fixed in **428 ms**:

```console
$ git psuh
git: 'psuh' is not a git command. See 'git --help'.
$ ffs
git push  [enter to run, esc to cancel] 428 ms
```

A misspelt branch, found in **428 ms**:

```console
$ git checkout mian
error: pathspec 'mian' did not match any file(s) known to git
$ ffs
git checkout main  [enter to run, esc to cancel] 428 ms
```

A wrong directory name, matched in **428 ms**:

```console
$ cd projcts
cd: no such file or directory: projcts
$ ffs
cd projects  [enter to run, esc to cancel] 428 ms
```

A forgotten `sudo`, added in **428 ms**:

```console
$ apt install ripgrep
E: Could not open lock file /var/lib/dpkg/lock-frontend - open (13: Permission denied)
$ ffs
sudo apt install ripgrep  [enter to run, esc to cancel] 428 ms
```

- **Your key, your provider.** Works with OpenRouter, Anthropic, OpenAI and local Ollama models.
- **Never repeats the failed command.** In tmux and Rex, the error is read from the screen.
- **One small binary.**

## Install

Build it from source.

```sh
git clone https://github.com/levijubb/forfuckssake.git
cd forfuckssake
cargo install --path .
```

This puts `ffs` in `~/.cargo/bin`, which must be on your `PATH`.

## Set up

Save an API key from OpenRouter, Anthropic or OpenAI:

```sh
ffs key
```

The key is kept in `~/.local/share/forfuckssake/keys.json`, unencrypted and readable only by your user.
It isn't in `~/.config` or your shell files, so it stays out of most dotfiles repos.

Or use a model you have pulled with [Ollama](https://ollama.com), which needs no key:

```sh
ffs ollama qwen3:4b
```

Then load the integration in your shell's startup file:

```sh
eval "$(command ffs init zsh)"  # ~/.zshrc
eval "$(command ffs init bash)" # ~/.bashrc
command ffs init fish | source  # ~/.config/fish/config.fish
```

## Providers

A saved Ollama model is used first. Otherwise the first saved key, in the order below, is used. If none is saved, `OPENROUTER_API_KEY`, `ANTHROPIC_API_KEY` and
`OPENAI_API_KEY` are checked in the same order. `ffs key list` shows what is set, and `ffs key remove openai`
deletes a saved key. `ffs key remove ollama` stops using Ollama.

| Provider   | Default model                                                      |
| ---------- | ------------------------------------------------------------------ |
| Ollama     | the one you chose, thinking off                                    |
| OpenRouter | `openai/gpt-oss-120b`, on Cerebras, then Groq, then any other host |
| Anthropic  | `claude-haiku-5-5`, thinking off                                   |
| OpenAI     | `gpt-6-luna`, reasoning off                                        |

Run `ffs bench` to see which is fastest from where you are. It makes five small requests to each provider
you have set up.

| Variable                                                       | Effect                                    |
| -------------------------------------------------------------- | ----------------------------------------- |
| `FFS_PROVIDER`                                                 | use `ollama`, `openrouter`, `anthropic` or `openai` |
| `FFS_MODEL`                                                    | use this model instead of the default     |
| `FFS_NO_OUTPUT=1`                                              | never send terminal output                |
| `OLLAMA_BASE_URL`, `OPENROUTER_BASE_URL`, `ANTHROPIC_BASE_URL`, `OPENAI_BASE_URL` | send requests to another address          |

## What is sent

Nothing is sent until you type `ffs`. Your provider then receives:

- the last command and its exit status
- the current directory and up to 80 of its file names
- up to 30 local git branch names and their upstreams
- names of installed programs similar to the one you typed
- in tmux or Rex, up to 40 lines of what the command printed

With Ollama at its default address, all of this stays on your machine, unless the model is one of Ollama's cloud models.

**If the command or its output contains a secret, that is sent too.** This project collects nothing itself.

## Uninstall

Remove the `ffs init` line from your startup file, then run `cargo uninstall forfuckssake` and delete
`~/.local/share/forfuckssake`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Changes are listed in [CHANGELOG.md](CHANGELOG.md).

Inspired by [thefuck](https://github.com/nvbn/thefuck), which does this with rules instead of a model.

[MIT](LICENSE)
