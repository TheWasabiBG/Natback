//! The pop-up window, the tray icon, and the line to the service.
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, State, WebviewWindowBuilder};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::rules::{Phase, Running, Status, Want, PIPE};
use crate::settings::{Settings, Wrong, AUTOSTART};

const TRAY: &str = "tray";
/// Windows says this while another window has the service's only line.
const PIPE_BUSY: i32 = 231;

struct App {
    settings: Mutex<Settings>,
    status: Mutex<Status>,
    want: watch::Sender<Want>,
}

#[derive(Clone, Serialize)]
struct View {
    settings: Settings,
    phase: Phase,
    /// One for each server, in the same order; nothing for a server that isn't running.
    running: Vec<Option<Running>>,
}

impl App {
    fn view(&self) -> View {
        let settings = self.settings.lock().unwrap().clone();
        let status = self.status.lock().unwrap();
        let running = settings.servers.iter().map(|s| {
            let t = s.target().ok().filter(|_| s.on)?;
            status.running.iter().find(|r| r.target == t).cloned()
        });
        View { running: running.collect(), phase: status.phase, settings }
    }
}

#[tauri::command]
fn view(app: State<App>) -> View {
    app.view()
}

#[tauri::command]
fn save(settings: Settings, app: State<App>) -> Result<View, Wrong> {
    settings.check()?;
    settings.save().map_err(|e| Wrong { field: "", message: format!("Windows didn't let Natback save that: {e}") })?;
    app.want.send_replace(settings.want());
    *app.settings.lock().unwrap() = settings;
    Ok(app.view())
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn show_status(app: &AppHandle, status: Status) {
    let state = app.state::<App>();
    if *state.status.lock().unwrap() == status { return }
    let tip = if status.phase == Phase::On { "Natback: on" } else { "Natback: off" };
    *state.status.lock().unwrap() = status;
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_tooltip(Some(tip));
    }
    let _ = app.emit("view", state.view());
}

/// Keeps a line to the service open for as long as Natback runs. The service lets go of the
/// address when it closes.
async fn link(app: AppHandle, mut want: watch::Receiver<Want>) {
    let mut busy = 0;
    loop {
        match ClientOptions::new().open(PIPE) {
            Ok(pipe) => {
                busy = 0;
                let (from, mut to) = tokio::io::split(pipe);
                let mut lines = BufReader::new(from).lines();
                want.mark_changed();
                loop {
                    tokio::select! {
                        got = want.changed() => {
                            if got.is_err() { return }
                            let mut line = serde_json::to_vec(&*want.borrow_and_update()).expect("plain data");
                            line.push(b'\n');
                            if to.write_all(&line).await.is_err() { break }
                        }
                        line = lines.next_line() => match line {
                            Ok(Some(l)) => if let Ok(s) = serde_json::from_str(&l) { show_status(&app, s) },
                            _ => break,
                        },
                    }
                }
            }
            Err(e) if e.raw_os_error() == Some(PIPE_BUSY) => {
                busy += 1;
                // The service needs a moment between two windows.
                if busy > 5 { show_status(&app, Status { phase: Phase::InUse, running: vec![] }) }
            }
            Err(_) => show_status(&app, Status { phase: Phase::NoService, running: vec![] }),
        }
        sleep(Duration::from_secs(1)).await;
    }
}

/// Opens the pop-up by the clock, or brings it forward. On its own thread, because Windows gets
/// stuck when a window is made while it is handling an event.
fn open(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(w) = app.get_webview_window("main") {
            let _ = (w.show(), w.set_focus());
            return;
        }
        let made = WebviewWindowBuilder::from_config(&app, &app.config().app.windows[0]).and_then(|b| {
            // Shown once drawn, so that it never flashes white.
            b.on_page_load(|w, p| {
                if p.event() == PageLoadEvent::Finished {
                    let _ = (w.show(), w.set_focus());
                }
            })
            .build()
        });
        let Ok(w) = made else { return };
        if let (Ok(Some(screen)), Ok(size)) = (w.primary_monitor(), w.outer_size()) {
            let (area, gap) = (screen.work_area(), (16.0 * screen.scale_factor()) as i32);
            let _ = w.set_position(PhysicalPosition::new(
                area.position.x + area.size.width as i32 - size.width as i32 - gap,
                area.position.y + area.size.height as i32 - size.height as i32 - gap,
            ));
        }
    });
}

pub fn run() {
    let settings = Settings::load();
    let hidden = settings.start_minimized && std::env::args().any(|a| a == AUTOSTART);
    let (want, wanted) = watch::channel(settings.want());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open(app)))
        .manage(App {
            settings: Mutex::new(settings),
            status: Mutex::new(Status { phase: Phase::Starting, running: vec![] }),
            want,
        })
        .invoke_handler(tauri::generate_handler![view, save, quit])
        .setup(move |app| {
            let items = [
                MenuItem::with_id(app, "open", "Open Natback", true, None::<&str>)?,
                MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
            ];
            TrayIconBuilder::with_id(TRAY)
                .icon(app.default_window_icon().expect("in tauri.conf.json").clone())
                .tooltip("Natback")
                .menu(&Menu::with_items(app, &[&items[0], &items[1]])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "open" => open(app),
                    _ => app.exit(0),
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        open(tray.app_handle());
                    }
                })
                .build(app)?;
            tauri::async_runtime::spawn(link(app.handle().clone(), wanted));
            if !hidden { open(app.handle()) }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Natback couldn't start")
        .run(|_, e| {
            // Closing the window leaves Natback in the tray. Quit gives a code; this has none.
            if let RunEvent::ExitRequested { api, code: None, .. } = e {
                api.prevent_exit();
            }
        });
}
