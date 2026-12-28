//! The only entry points from the interface.

use tauri::{AppHandle, State, WebviewWindow};

use crate::{platform, publish, vrc::Value, AppState, View};

type CommandResult = Result<(), String>;

#[tauri::command]
pub fn get_state(state: State<'_, AppState>) -> View {
    state.view()
}

#[tauri::command]
pub fn select_parameter(app: AppHandle, state: State<'_, AppState>, name: String) -> CommandResult {
    let result = state.session.lock().unwrap().choose(&name);
    publish(&app);
    result.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_toggle(app: AppHandle, state: State<'_, AppState>, on: bool) -> CommandResult {
    let action = if on { "Turn on" } else { "Turn off" };
    state.focus.lock().unwrap().note(&format!(
        "Clicked {action}. Focus is on: {}",
        platform::foreground()
    ));
    let result = send_toggle(&state, on).await;
    if result.is_err() {
        state.session.lock().unwrap().send_failed();
    }
    publish(&app);
    result
}

async fn send_toggle(state: &AppState, on: bool) -> CommandResult {
    let link = match state.link.get() {
        Some(link) => link.clone()?,
        None => return Err("Still starting. Try again in a moment.".into()),
    };
    // Marked as sent first, because VRChat can answer before `send` returns.
    let name = state
        .session
        .lock()
        .unwrap()
        .begin_send(on)
        .map_err(|e| e.to_string())?;
    link.send(&name, Value::Bool(on))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_keep_focus(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    enabled: bool,
) -> CommandResult {
    window
        .set_always_on_top(enabled)
        .and_then(|()| window.set_focusable(!enabled))
        .map_err(|e| format!("Could not change the window: {e}"))?;
    *state.keep_focus.lock().unwrap() = enabled;
    state.focus.lock().unwrap().note(if enabled {
        "Mode: keep focus in VRChat"
    } else {
        "Mode: normal window"
    });
    publish(&app);
    Ok(())
}
