//! Tauri commands, one module per area. Every command returns
//! `Result<_, String>` with errors mapped to display strings, no `unwrap()`.

pub mod about;
pub mod agent;
pub mod boundary;
pub mod capture;
pub mod credentials;
pub mod discovery;
pub mod files;
pub mod hosts;
pub mod menu;
pub mod rdpfile;
pub mod session;
pub mod ssh;
pub mod support;

pub(crate) async fn protected_profile(
    app: &tauri::AppHandle,
    id: Option<&str>,
) -> Result<bool, String> {
    use tauri::Manager;
    let Some(id) = id else {
        return Ok(vnc_store::HostProfile::connection_is_protected(None));
    };
    let id = id.to_owned();
    let store = app.state::<crate::state::AppState>().store.clone();
    blocking(move || store.get_host(&id))
        .await?
        .map(|profile| profile.protected())
        .ok_or_else(|| "The saved connection profile no longer exists.".into())
}

/// Run a blocking storage/keychain closure off the async runtime and flatten
/// both the join error and the inner error into a display `String`.
pub(crate) async fn blocking<T, E, F>(f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, E> + Send + 'static,
    T: Send + 'static,
    E: std::fmt::Display + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}
