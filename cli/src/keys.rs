//! Single keys from the terminal, for `quiz ask` to react to Space without
//! waiting for Enter.
//!
//! The terminal is in raw mode while [`Keys`] lives: nothing typed is echoed,
//! Ctrl-C comes as a key and not as a signal, and a newline written to it
//! does not return the cursor to the start of the line by itself. Dropping
//! [`Keys`] puts the terminal back the way it was.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal,
};
use tokio::sync::mpsc;

/// A key `quiz ask` cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Space,
    /// Ctrl-C, which raw mode keeps from being a signal.
    Interrupt,
}

/// The keys pressed in the terminal, read by a thread of its own.
pub struct Keys {
    receiver: mpsc::UnboundedReceiver<Key>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// How often the reading thread checks whether it is to stop.
const POLL: Duration = Duration::from_millis(50);

impl Keys {
    /// Switches the terminal to raw mode and starts reading keys, or returns
    /// `None` if the terminal cannot do that.
    pub fn start() -> Option<Self> {
        terminal::enable_raw_mode().ok()?;
        let (sender, receiver) = mpsc::unbounded_channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let stop = stop.clone();
            move || {
                // Polling, not blocking in `read`, so that the thread ends
                // when asked to and leaves later keys to whoever reads next.
                while !stop.load(Ordering::Relaxed) {
                    match event::poll(POLL) {
                        Ok(false) => {}
                        Ok(true) => match event::read() {
                            Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                                let key = match key.code {
                                    KeyCode::Enter => Key::Enter,
                                    KeyCode::Char(' ') => Key::Space,
                                    KeyCode::Char('c')
                                        if key.modifiers.contains(KeyModifiers::CONTROL) =>
                                    {
                                        Key::Interrupt
                                    }
                                    _ => continue,
                                };
                                if sender.send(key).is_err() {
                                    return;
                                }
                            }
                            Ok(_) => {}
                            Err(_) => return,
                        },
                        Err(_) => return,
                    }
                }
            }
        });
        Some(Self {
            receiver,
            stop,
            thread: Some(thread),
        })
    }

    /// The next key; pending forever once the terminal cannot be read.
    pub async fn next(&mut self) -> Key {
        match self.receiver.recv().await {
            Some(key) => key,
            None => std::future::pending().await,
        }
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = terminal::disable_raw_mode();
    }
}
