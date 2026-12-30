#![windows_subsystem = "windows"]

mod app;
mod net;
mod relay;
mod rules;
mod service;
mod session;
mod settings;

fn main() {
    let job = match std::env::args().nth(1).as_deref() {
        Some("--service") => service::run,
        Some("--install-service") => service::install,
        Some("--stop-service") => service::stop,
        Some("--uninstall-service") => service::uninstall,
        _ => return app::run(),
    };
    if job().is_err() {
        std::process::exit(1);
    }
}
