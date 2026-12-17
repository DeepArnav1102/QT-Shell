use portable_pty::{Child, CommandBuilder, ExitStatus, PtySize, native_pty_system};
use std::{
    io::{self, Read, Write},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};

pub enum Input {
    Bytes(Vec<u8>),
    Resize(PtySize),
}

pub struct Session {
    child: Box<dyn Child + Send + Sync>,
    input: SyncSender<Input>,
    pub output: Receiver<io::Result<Vec<u8>>>,
}

/// Returns the command for the first pane and whether to print the launch banner.
pub fn command() -> Result<(CommandBuilder, bool), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let Some(flag) = args.next() else {
        return Ok((shell()?, true));
    };
    if flag != "-e" {
        return Err("usage: qt-shell [-e program [arguments...]]".into());
    }
    let mut cmd = CommandBuilder::new(args.next().ok_or("expected program after -e")?);
    cmd.args(args);
    cmd.cwd(std::env::current_dir()?);
    Ok((cmd, false))
}

pub fn shell() -> Result<CommandBuilder, Box<dyn std::error::Error>> {
    let mut cmd = CommandBuilder::new_default_prog();
    cmd.cwd(std::env::current_dir()?);
    Ok(cmd)
}

impl Session {
    pub fn spawn(
        mut cmd: CommandBuilder,
        size: PtySize,
        wake: impl Fn() + Send + Clone + 'static,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let pair = native_pty_system().openpty(size)?;
        let mut reader = pair.master.try_clone_reader()?;
        let mut writer = pair.master.take_writer()?;
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);

        let (input, requests) = mpsc::sync_channel(256);
        let (events, output) = mpsc::sync_channel(16);
        // Establish ownership before spawning threads so setup failures reap the child too.
        let session = Self {
            child,
            input,
            output,
        };
        let errors = events.clone();
        let notify = wake.clone();
        thread::Builder::new()
            .name("pty-writer".into())
            .spawn(move || {
                for request in requests {
                    let result = match request {
                        Input::Bytes(bytes) => writer.write_all(&bytes),
                        Input::Resize(size) => pair.master.resize(size).map_err(io::Error::other),
                    };
                    if let Err(e) = result {
                        let _ = errors.send(Err(e));
                        notify();
                        break;
                    }
                }
            })?;
        thread::Builder::new()
            .name("pty-reader".into())
            .spawn(move || {
                let mut buf = [0; 8192];
                loop {
                    let event = match reader.read(&mut buf) {
                        Ok(0) => {
                            wake();
                            break;
                        }
                        Ok(n) => Ok(buf[..n].to_vec()),
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                        Err(e) => Err(e),
                    };
                    let failed = event.is_err();
                    if events.send(event).is_err() {
                        break;
                    }
                    wake();
                    if failed {
                        break;
                    }
                }
            })?;
        Ok(session)
    }

    pub fn send(&self, message: Input) {
        if let Err(error) = self.input.try_send(message) {
            eprintln!("PTY request dropped: {error}");
        }
    }

    pub fn status(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            if let Err(e) = self.child.kill() {
                eprintln!("Could not stop child: {e}");
                return;
            }
            if let Err(e) = self.child.wait() {
                eprintln!("Could not reap child: {e}");
            }
        }
    }
}

pub fn pty_size(cols: usize, rows: usize, width: usize, height: usize) -> PtySize {
    PtySize {
        rows: rows as u16,
        cols: cols as u16,
        pixel_width: (cols * width).min(u16::MAX as usize) as u16,
        pixel_height: (rows * height).min(u16::MAX as usize) as u16,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn child_has_a_controlling_terminal_and_receives_input_and_resize() {
        let mut cmd = CommandBuilder::new("/bin/sh");
        cmd.args(["-c", "test -t 0 && test -t 1 || exit 2; read word; printf '%s:' \"$word\"; stty size; exit 7"]);
        let mut session = Session::spawn(cmd, PtySize::default(), || {}).unwrap();
        session.send(Input::Resize(pty_size(51, 13, 9, 22)));
        session.send(Input::Bytes(b"hello\r".to_vec()));
        let mut bytes = Vec::new();
        while !String::from_utf8_lossy(&bytes).contains("hello:13 51") {
            bytes.extend(
                session
                    .output
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap()
                    .unwrap(),
            );
        }
        assert_eq!(session.child.wait().unwrap().exit_code(), 7);
    }
}
