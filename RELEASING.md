# Releasing

1. Set `version` in `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
2. In `CHANGELOG.md`, rename Unreleased to `## [X.Y.Z] - YYYY-MM-DD` and add an empty Unreleased above it.
3. Commit, then `git tag vX.Y.Z && git push origin main vX.Y.Z`.

The tag starts the release workflow. It checks that the tag, `Cargo.toml` and changelog agree, builds macOS and
Linux binaries and `.deb` packages, attests where they were built, and creates the GitHub release. If the tap is set
up, it updates the Homebrew formula too.

4. Run `cargo publish`. A published version can't be replaced, so do this last.

## Registries

**Homebrew tap.** Create a public repository named `homebrew-tap`. Make a fine-grained token with write access to
its contents only, and save it in this repository as the Actions secret `HOMEBREW_TAP_TOKEN`. Until then the
release attaches the formula and skips the tap.

**Homebrew core** (`brew install forfuckssake`) takes only projects that are already well known, and wants a
formula that builds from source. See its
[acceptable formulae](https://docs.brew.sh/Acceptable-Formulae) page.

**apt.** The release's `.deb` files install with `sudo apt install ./file.deb`. For `apt install forfuckssake`,
either host a signed apt repository containing them, or get the package into Debian through a
[request for packaging](https://www.debian.org/devel/wnpp/).
