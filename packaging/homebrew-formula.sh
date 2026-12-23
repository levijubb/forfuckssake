#!/bin/sh
# Prints the Homebrew formula for a release.
# Usage: homebrew-formula.sh VERSION DIR, where DIR holds the release's .tar.gz files.
set -eu
version=$1
dir=$2
base="https://github.com/levijubb/forfuckssake/releases/download/v$version"

source_for() {
  file="ffs-$version-$1.tar.gz"
  sha=$(shasum -a 256 "$dir/$file" | cut -d ' ' -f 1)
  printf '      url "%s/%s"\n      sha256 "%s"\n' "$base" "$file" "$sha"
}

mac_arm=$(source_for aarch64-apple-darwin)
mac_intel=$(source_for x86_64-apple-darwin)
linux_arm=$(source_for aarch64-unknown-linux-musl)
linux_intel=$(source_for x86_64-unknown-linux-musl)

cat <<RUBY
class Forfuckssake < Formula
  desc "Corrects your last shell command with a very fast LLM"
  homepage "https://github.com/levijubb/forfuckssake"
  version "$version"
  license "MIT"

  on_macos do
    on_arm do
$mac_arm
    end
    on_intel do
$mac_intel
    end
  end

  on_linux do
    on_arm do
$linux_arm
    end
    on_intel do
$linux_intel
    end
  end

  def install
    bin.install "ffs"
    man1.install "ffs.1"
  end

  def caveats
    <<~EOS
      Set OPENROUTER_API_KEY, ANTHROPIC_API_KEY or OPENAI_API_KEY, then add this to ~/.zshrc:
        eval "\$(command ffs init zsh)"
      For bash and fish, see: ffs --help
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/ffs --version")
  end
end
RUBY
