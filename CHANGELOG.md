# Changelog

This file follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `ffs` suggests a fix for the last command; Enter runs it in the current shell and adds it to history.
- Shell integration for zsh, bash and fish.
- OpenRouter, Anthropic and OpenAI support, with a fast default model for each.
- The failed command's output is read from tmux or Rex, so the command is never run again.
- Local models through Ollama, set with `ffs ollama MODEL`.
- `ffs key` saves an API key for ffs, so it needn't be in a shell startup file.
- `ffs bench` times each provider you have a key for.
- A man page.

[Unreleased]: https://github.com/levijubb/forfuckssake/commits/main
