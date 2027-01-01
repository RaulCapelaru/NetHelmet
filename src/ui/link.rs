//! Talks to the service on its own thread so the window never freezes.
#![cfg_attr(not(windows), allow(dead_code))]
use crate::model::*;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Starting,
    Install,
    /// Version that is installed now.
    Update(String),
    Stopped,
    Ready,
    /// NetHelmet was removed while the window was open.
    Gone,
}

pub enum Ask {
    Do(Req),
    Install { desktop: bool },
    Start,
}

pub enum Msg {
    Phase(Phase),
    Snap(Box<Snapshot>),
    Backup(Backup),
    Err(String),
    Busy(bool),
    /// The program now runs from Program Files; this window can close.
    Installed,
}

pub struct Link {
    pub tx: Sender<Ask>,
    pub rx: Receiver<Msg>,
}

impl Link {
    pub fn demo(ctx: egui::Context) -> Link {
        let (tx, arx) = channel::<Ask>();
        let (mtx, rx) = channel();
        std::thread::spawn(move || {
            let mut core = crate::mock::demo();
            let _ = mtx.send(Msg::Phase(Phase::Ready));
            loop {
                let _ = mtx.send(Msg::Snap(Box::new(core.snapshot())));
                ctx.request_repaint();
                match arx.recv_timeout(Duration::from_secs(2)) {
                    Ok(Ask::Do(r)) => {
                        let _ = match core.handle(r) {
                            Resp::Backup(b) => mtx.send(Msg::Backup(b)),
                            Resp::Err(e) => mtx.send(Msg::Err(e)),
                            Resp::Ok(_) => Ok(()),
                        };
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                    _ => core.tick(),
                }
            }
        });
        Link { tx, rx }
    }

    #[cfg(windows)]
    pub fn real(ctx: egui::Context) -> Link {
        use crate::win::{pipe::Client, setup};
        let (tx, arx) = channel::<Ask>();
        let (mtx, rx) = channel();
        std::thread::spawn(move || {
            crate::win::com();
            let mut client: Option<Client> = None;
            let mut pending: Option<Req> = None;
            let mut misses = 0;
            let mut icon_checked = false;
            let say = |m: Msg| {
                let _ = mtx.send(m);
                ctx.request_repaint();
            };
            loop {
                if crate::win::tray::quit_asked() {
                    say(Msg::Phase(Phase::Gone));
                }
                if client.is_none() {
                    let phase = match setup::status() {
                        setup::Status::NotInstalled if setup::running_installed() => Phase::Gone,
                        setup::Status::NotInstalled => Phase::Install,
                        setup::Status::Other(v) => Phase::Update(v),
                        setup::Status::Stopped => Phase::Stopped,
                        setup::Status::Running => match Client::connect() {
                            Ok(c) => {
                                client = Some(c);
                                misses = 0;
                                Phase::Ready
                            }
                            Err(_) if misses < 8 => {
                                misses += 1;
                                Phase::Starting
                            }
                            Err(_) => Phase::Stopped,
                        },
                    };
                    say(Msg::Phase(phase));
                }
                if let Some(c) = &mut client {
                    let user = pending.is_some();
                    match c.ask(&pending.take().unwrap_or(Req::Snapshot)) {
                        Ok(Resp::Ok(s)) => {
                            // After Quit, opening the app brings the icon back.
                            if !std::mem::replace(&mut icon_checked, true) && s.tray && !crate::win::tray::is_open() {
                                let _ = c.ask(&Req::Tray(true));
                            }
                            say(Msg::Snap(s))
                        }
                        Ok(Resp::Backup(b)) => say(Msg::Backup(b)),
                        Ok(Resp::Err(e)) => say(Msg::Err(e)),
                        Err(_) => {
                            client = None;
                            if user {
                                say(Msg::Err("offline".into()));
                            }
                        }
                    }
                    if user {
                        say(Msg::Busy(false));
                    }
                }
                match arx.recv_timeout(Duration::from_millis(if client.is_some() { 1500 } else { 700 })) {
                    Ok(Ask::Do(r)) => pending = Some(r),
                    Ok(Ask::Install { desktop }) => {
                        client = None;
                        say(Msg::Busy(true));
                        match setup::install(desktop).and_then(|_| if setup::running_installed() { Ok(false) } else { setup::launch_installed().map(|_| true) }) {
                            Ok(true) => say(Msg::Installed),
                            Ok(false) => {}
                            Err(e) => say(Msg::Err(e)),
                        }
                        say(Msg::Busy(false));
                    }
                    Ok(Ask::Start) => {
                        client = None;
                        misses = 0;
                        say(Msg::Busy(true));
                        if let Err(e) = setup::start() {
                            say(Msg::Err(e));
                        }
                        say(Msg::Busy(false));
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Link { tx, rx }
    }
}
