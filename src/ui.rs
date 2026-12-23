use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;
use std::time::Duration;

pub fn waiting() {
    eprint!("\x1b[2m…\x1b[0m");
}

pub fn clear_line() {
    eprint!("\r\x1b[K");
}

/// Shows the command and waits for a key. Enter accepts; every other key cancels.
pub fn confirm(command: &str, took: Duration) -> Result<bool, String> {
    let mut tty = open_tty()?;
    let raw = RawMode::enter(&tty)?;
    let _ = write!(
        tty,
        "\x1b[1;32m{command}\x1b[0m  \x1b[2m[enter to run, esc to cancel] {} ms\x1b[0m",
        took.as_millis()
    );
    let mut key = [0u8; 16];
    let n = tty.read(&mut key).unwrap_or(0);
    drop(raw);
    let _ = writeln!(tty);
    Ok(matches!(key[..n], [b'\r' | b'\n']))
}

/// Reads one line without showing it. Returns None if Escape or Ctrl-C is pressed.
pub fn read_secret(prompt: &str) -> Result<Option<String>, String> {
    let mut tty = open_tty()?;
    let raw = RawMode::enter(&tty)?;
    let _ = write!(tty, "{prompt}");
    let mut secret = Vec::new();
    let mut byte = [0u8];
    let entered = loop {
        match tty.read(&mut byte) {
            Ok(1) => {}
            _ => break false,
        }
        match byte[0] {
            b'\r' | b'\n' => break true,
            0x03 | 0x04 | 0x1b => break false,
            0x08 | 0x7f => {
                secret.pop();
            }
            0x15 => secret.clear(),
            b => secret.push(b),
        }
    };
    drop(raw);
    let _ = writeln!(tty);
    Ok(entered.then(|| String::from_utf8_lossy(&secret).into_owned()))
}

fn open_tty() -> Result<File, String> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|e| format!("can't open the terminal: {e}"))
}

struct RawMode {
    fd: i32,
    saved: libc::termios,
}

impl RawMode {
    fn enter(tty: &File) -> Result<Self, String> {
        let fd = tty.as_raw_fd();
        let mut saved = MaybeUninit::uninit();
        if unsafe { libc::tcgetattr(fd, saved.as_mut_ptr()) } != 0 {
            return Err("can't read the terminal settings".into());
        }
        let saved = unsafe { saved.assume_init() };
        let mut raw = saved;
        raw.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG);
        // TCSAFLUSH drops keys typed before the suggestion was visible.
        if unsafe { libc::tcsetattr(fd, libc::TCSAFLUSH, &raw) } != 0 {
            return Err("can't change the terminal settings".into());
        }
        Ok(Self { fd, saved })
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.saved) };
    }
}
