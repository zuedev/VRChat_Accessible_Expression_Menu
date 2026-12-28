mod commands;
mod focus_log;
mod platform;
mod session;
pub mod vrc;

use std::{
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, RunEvent};

use focus_log::FocusLog;
use session::{Session, Snapshot};
use vrc::VrcLink;

const FOCUS_CHECK_INTERVAL: Duration = Duration::from_millis(20);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);

pub(crate) struct AppState {
    session: Mutex<Session>,
    focus: Mutex<FocusLog>,
    keep_focus: Mutex<bool>,
    /// Set once the OSC library has started, or failed to.
    link: OnceLock<Result<Arc<dyn VrcLink>, String>>,
}

/// Everything the interface shows.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct View {
    #[serde(flatten)]
    session: Snapshot,
    keep_focus: bool,
    problem: Option<String>,
    focus_log: Vec<String>,
    focus_log_path: Option<String>,
}

impl AppState {
    fn view(&self) -> View {
        let focus = self.focus.lock().unwrap();
        View {
            session: self.session.lock().unwrap().snapshot(),
            keep_focus: *self.keep_focus.lock().unwrap(),
            problem: self
                .link
                .get()
                .and_then(|link| Some(link.as_ref().err()?.clone())),
            focus_log: focus.lines(),
            focus_log_path: focus.path.as_ref().map(|p| p.display().to_string()),
        }
    }
}

pub(crate) fn publish(app: &AppHandle) {
    let view = app.state::<AppState>().view();
    if let Err(error) = app.emit("state", view) {
        log::warn!("could not update the interface: {error}");
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let log_path = app.path().app_log_dir().ok().map(|d| d.join("focus.log"));
            app.manage(AppState {
                session: Mutex::default(),
                focus: Mutex::new(FocusLog::new(log_path)),
                keep_focus: Mutex::new(false),
                link: OnceLock::new(),
            });
            watch_focus(app.handle().clone());
            tauri::async_runtime::spawn(run_link(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::select_parameter,
            commands::set_toggle,
            commands::set_keep_focus,
        ])
        .build(tauri::generate_context!())
        .expect("failed to start the app");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            if let Some(Ok(link)) = app.state::<AppState>().link.get() {
                let _ = tauri::async_runtime::block_on(async {
                    tokio::time::timeout(CLOSE_TIMEOUT, link.close()).await
                });
            }
        }
    });
}

async fn run_link(app: AppHandle) {
    let (sender, mut events) = tokio::sync::mpsc::unbounded_channel();
    let link = vrc::connect(sender)
        .await
        .map_err(|error| format!("Could not start OSC: {error}"));
    let _ = app.state::<AppState>().link.set(link);
    publish(&app);

    while let Some(event) = events.recv().await {
        let changed = {
            let state = app.state::<AppState>();
            let mut session = state.session.lock().unwrap();
            let before = session.snapshot();
            session.apply(event);
            before != session.snapshot()
        };
        // Avatars send many parameters every frame. Only redraw for visible changes.
        if changed {
            publish(&app);
        }
    }
}

fn watch_focus(app: AppHandle) {
    std::thread::spawn(move || loop {
        let moved = {
            let state = app.state::<AppState>();
            let mut focus = state.focus.lock().unwrap();
            focus.observe(platform::foreground())
        };
        if moved {
            publish(&app);
        }
        std::thread::sleep(FOCUS_CHECK_INTERVAL);
    });
}
