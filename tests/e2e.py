"""Drives real shells through ffs against a mock provider.

Usage: python3 tests/e2e.py [ollama] [zsh] [bash] [fish] [tmux]
FFS_BIN chooses the binary; the default is target/debug/ffs.
"""

import fcntl
import http.server
import json
import os
import pty
import re
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.abspath(os.environ.get("FFS_BIN", os.path.join(ROOT, "target/debug/ffs")))
KEYS = {"OLLAMA": "", "OPENROUTER": "sk-or-test", "ANTHROPIC": "sk-ant-test", "OPENAI": "sk-test"}
FIXES = {"cd projcts": "cd projects", "ecoh hi": "echo hi"}
READY = "esc to cancel"
SHELLS = {
    "ollama": (["zsh", "-f", "-i"], "OLLAMA"),
    "zsh": (["zsh", "-f", "-i"], "ANTHROPIC"),
    "bash": (["bash", "--norc", "--noprofile", "-i"], "OPENAI"),
    "fish": (["fish", "--no-config", "-i"], "OPENROUTER"),
    # Without escape-time, older tmux versions join Escape to the next key typed within 500 ms.
    "tmux": (["tmux", "-L", f"ffs-test-{os.getpid()}", "-f", "/dev/null", "start", ";",
              "set", "-s", "escape-time", "10", ";", "new", "zsh -f -i"], "OPENROUTER"),
}


class Provider(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        key = self.headers["x-api-key"] or self.headers.get("authorization", "").removeprefix("Bearer ")
        self.server.keys.add(key)
        prompt = body["messages"][-1]["content"]
        self.server.prompts.append(prompt)
        command = re.match(r"Command: (.*)", prompt)[1]
        answer = FIXES.get(command, command)
        if self.path.endswith("/messages"):
            reply = {"stop_reason": "end_turn", "content": [{"type": "text", "text": answer}]}
        else:
            reply = {"choices": [{"finish_reason": "stop", "message": {"content": answer}}]}
        data = json.dumps(reply).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args):
        pass


class Terminal:
    def __init__(self, argv, env, cwd):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(cwd)
            os.execvpe(argv[0], argv, env)
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
        self.unread = ""
        self.log = ""

    def _pump(self, seconds):
        if not select.select([self.fd], [], [], seconds)[0]:
            return
        try:
            data = os.read(self.fd, 65536)
        except OSError:
            return
        # fish asks the terminal to identify itself and waits for the answer.
        if b"\x1b[c" in data or b"\x1b[0c" in data:
            os.write(self.fd, b"\x1b[?62c")
        text = data.decode(errors="replace")
        self.unread += text
        self.log += text

    def settle(self, seconds=0.4):
        end = time.time() + seconds
        while time.time() < end:
            self._pump(0.05)

    def send(self, keys):
        self.settle()
        self.unread = ""
        os.write(self.fd, keys.encode())

    def expect(self, text, seconds=10):
        end = time.time() + seconds
        while text not in self.unread:
            if time.time() > end:
                raise AssertionError(f"never saw {text!r}")
            self._pump(0.05)


def scenario(term, shell, key, prompts, work):
    init = "command ffs init fish | source" if shell == "fish" else (
        f'eval "$(command ffs init {"bash" if shell == "bash" else "zsh"})"')
    marks = iter(range(100, 200))
    count = os.path.join(work, "count")

    def alive():
        n = next(marks)
        term.send(f"printf 'mark%s\\n' {n}\r")
        term.expect(f"mark{n}")

    term.settle(1.5)
    term.send(init + "\r")
    alive()

    if shell == "ollama":
        print("  ffs ollama needs no key")
        term.send("ffs ollama test-model\r")
        term.expect("will now use test-model")
        alive()
    else:
        print("  ffs key saves a key without showing it")
        term.send("ffs key\r")
        term.expect("press Enter: ")
        term.send(key + "\r")
        term.expect("Saved your")
        alive()
        assert key not in term.log, "the key was shown"

    def suggest(typo, fix):
        term.send(typo + "\r")
        term.send("ffs\r")
        term.expect(READY)
        assert fix in term.unread, "the fix was not shown"

    print("  Enter runs the fix in the current shell")
    suggest("cd projcts", "cd projects")
    term.send("\r")
    term.send("pwd > \"$OUT\"\r")
    alive()
    with open(os.path.join(work, "out")) as f:
        assert f.read().strip().endswith("/projects")
    assert re.search(r"Exit status: [1-9]", prompts[0]), prompts[0]
    if shell == "tmux":
        assert "Output:\ncd: no such file or directory: projcts\n\n" in prompts[0], prompts[0]

    FIXES["tuoch"] = f"echo ran >> {count}"
    for name, key in (("Escape", "\x1b"), ("Ctrl-C", "\x03")):
        print(f"  {name} cancels")
        suggest("tuoch", "echo ran")
        term.send(key)
        alive()
        assert not os.path.exists(count), "a cancelled command ran"

    print("  Enter pressed too early is ignored")
    term.send("tuoch\r")
    term.send("ffs\r\r")
    term.expect(READY)
    term.settle()
    assert not os.path.exists(count), "it ran without confirmation"
    term.send("\r")
    alive()
    with open(count) as f:
        assert f.read() == "ran\n"


def run(shell):
    argv, provider = SHELLS[shell]
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    server.prompts, server.keys = [], set()
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as work:
        for name in ("bin", "home", "cwd/projects"):
            os.makedirs(os.path.join(work, name))
        shutil.copy(BIN, os.path.join(work, "bin/ffs"))
        env = {
            "PATH": os.path.join(work, "bin") + os.pathsep + os.environ["PATH"],
            "HOME": os.path.join(work, "home"),
            "TERM": "xterm-256color",
            "LANG": "C.UTF-8",
            "PS1": "% ",
            "OUT": os.path.join(work, "out"),
            # The saved key must win over this one.
            "OPENROUTER_API_KEY": "from-environment",
            f"{provider}_BASE_URL": f"http://127.0.0.1:{server.server_port}",
        }
        term = Terminal(argv, env, os.path.join(work, "cwd"))
        try:
            scenario(term, shell, KEYS[provider], server.prompts, work)
            assert server.keys == {KEYS[provider]}, f"wrong key sent: {server.keys}"
            return True
        except AssertionError as e:
            print(f"  FAILED: {e}\n--- terminal\n{term.log}")
            return False
        finally:
            if shell == "tmux":
                subprocess.run([*argv[:3], "kill-server"], stderr=subprocess.DEVNULL)
            os.close(term.fd)


if __name__ == "__main__":
    failed = []
    for shell in sys.argv[1:] or ["zsh", "bash", "ollama"]:
        print(shell)
        if not run(shell):
            failed.append(shell)
    sys.exit(f"failed: {', '.join(failed)}" if failed else 0)
