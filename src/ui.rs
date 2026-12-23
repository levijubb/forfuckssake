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
    let mut tty = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|e| format!("can't open the terminal: {e}"))?;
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
