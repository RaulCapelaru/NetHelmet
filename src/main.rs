#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! NetHelmet: a clear, bilingual interface for Windows Firewall.
//! One program is the window, the background service and the installer.
mod core;
mod countries;
mod explain;
mod geo;
mod mock;
mod model;
mod paths;
mod regrule;
mod ruletext;
mod ui;
#[cfg(windows)]
mod win;

/// Day of the week (Monday is 0) and minutes after midnight.
pub fn local_now() -> (u8, u16) {
    use chrono::{Datelike, Timelike};
    let t = chrono::Local::now();
    (t.weekday().num_days_from_monday() as u8, (t.hour() * 60 + t.minute()) as u16)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    let after = |a: &str| args.iter().position(|x| x == a).and_then(|i| args.get(i + 1)).map(|s| s.as_str());
    #[cfg(windows)]
    {
        if has("--service") {
            let _ = win::service::run();
            return;
        }
        if has("--tray") {
            win::tray::run();
            return;
        }
        // Everything else changes the firewall, so Windows asks for permission once.
        if !has("--demo") && !win::elevated() {
            let wait = has("--install") || has("--uninstall");
            // Only known words are passed on, never text from outside.
            let known = ["--install", "--uninstall", "--quiet", "--no-desktop"];
            let mut line: Vec<&str> = known.into_iter().filter(|k| has(k)).collect();
            if after("--page") == Some("guard") {
                line.push("--page guard");
            }
            if let Some(p) = after("--profile").and_then(win::tray::profile_word) {
                line.push("--profile");
                line.push(p);
            }
            let code = win::run_as_admin(&line.join(" "), wait);
            std::process::exit(code.unwrap_or(1223) as i32);
        }
        let quiet = has("--quiet");
        let done = |r: Result<(), String>, ok: &str| {
            match &r {
                Ok(()) if !quiet && !ok.is_empty() => {
                    win::message("NetHelmet", ok, false);
                }
                Err(e) if !quiet => {
                    win::message("NetHelmet", e, false);
                }
                _ => {}
            }
            std::process::exit(r.is_err() as i32)
        };
        if has("--install") {
            done(win::setup::install(!has("--no-desktop")), "");
        }
        if has("--uninstall") {
            if quiet || win::message("NetHelmet", "Remove NetHelmet? Your firewall returns to the way it was before.\n\nElimini NetHelmet? Firewall-ul revine cum era înainte.", true) {
                done(win::setup::uninstall(), "NetHelmet was removed.\n\nNetHelmet a fost eliminat.");
            }
            return;
        }
        if let Some(w) = after("--profile") {
            done(win::tray::set_profile(w), "");
        }
        if !has("--demo") && !has("--new") && win::setup::running_installed() && win::show_open_window() {
            return;
        }
    }
    if let Err(e) = ui::run(has("--demo"), after("--page")) {
        #[cfg(windows)]
        win::message("NetHelmet", &format!("The window could not open. Update the graphics driver and try again.\n\n{e}"), false);
        #[cfg(not(windows))]
        eprintln!("{e}");
    }
}
