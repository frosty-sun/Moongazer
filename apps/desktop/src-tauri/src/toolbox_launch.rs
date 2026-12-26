// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The toolbox's game launch: the launch settings, finding the game, the
//! server schemes, and starting the game as the page asks: plainly, or
//! through the FullTrust helper with the Island enhancements and the plugins
//! loaded into it. Changed settings reach the plugins while the game runs.

mod content;
mod fulltrust;
mod game;
mod island;
mod registry;
mod settings;

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Context;
use md5::{Digest, Md5};
use reqwest::Client as Http;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use winreg::RegValue;

use crate::capture::service::GAME_PROCESSES;
use crate::launcher::{Client, Launcher};
use crate::snapshots::Storage;
use crate::toolbox_auth::hoyolab;
use crate::toolbox_auth::{self, AuthError};
use crate::win::{self, capture::Running};
use content::Content;
use fulltrust::{FullTrustClient, FulltrustError};
use game::{GameInfo, SCHEMES, Scheme};
use island::{IslandEnvironment, IslandShared};
use settings::{LaunchConfig, LaunchSettings, SettingsError};

/// The event the game's status goes out on whenever it changes.
const CHANGED: &str = "toolbox-game-status";
/// The largest channel package that is accepted.
const MAX_SDK_BYTES: u64 = 512 * 1024 * 1024;

/// The game this app started, as long as it runs.
struct Run {
    pid: u32,
    started_at: u64,
    island_state: u32,
    message: String,
}

struct Inner {
    config: Result<LaunchConfig, SettingsError>,
    launching: bool,
    run: Option<Run>,
}

/// The toolbox's folder and the content files, as the start needs them on
/// its own thread.
struct Files {
    dir: PathBuf,
    content: Content,
}

pub struct ToolboxLaunch {
    inner: Arc<Mutex<Inner>>,
    content: Content,
    /// The toolbox's folder in the data directory: caches, and the content.
    dir: PathBuf,
    client: Http,
}

impl ToolboxLaunch {
    pub fn new(storage: &Storage, data_dir: &Path) -> reqwest::Result<Self> {
        let dir = data_dir.join("toolbox");
        Ok(Self {
            inner: Arc::new(Mutex::new(Inner {
                config: LaunchConfig::load(storage),
                launching: false,
                run: None,
            })),
            content: Content::new(&dir),
            dir,
            client: hoyolab::client()?,
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The saved settings. A read that failed is retried, so a repaired
    /// database is noticed without a restart.
    fn config(&self, storage: &Storage) -> Result<LaunchConfig, Error> {
        {
            let inner = self.lock();
            if let Ok(config) = &inner.config {
                return Ok(config.clone());
            }
        }
        let config = LaunchConfig::load(storage)?;
        self.lock().config = Ok(config.clone());
        Ok(config)
    }

    fn save_config(&self, storage: &Storage, config: &LaunchConfig) -> Result<(), Error> {
        config.save(storage)?;
        self.lock().config = Ok(config.clone());
        Ok(())
    }

    /// The settings with the game's folder, as the page gets them.
    fn view(&self, config: &LaunchConfig) -> LaunchView {
        let (game, game_error) = if config.game_path.as_os_str().is_empty() {
            (None, None)
        } else {
            match validate_game(&config.game_path) {
                Ok(info) => (Some(GameView::from(&info)), None),
                Err(err) => (None, Some(err.to_string_view())),
            }
        };
        LaunchView {
            config: config.clone(),
            game,
            game_error,
            schemes: SCHEMES.iter().map(SchemeView::from).collect(),
        }
    }
}

/// Why a launch request failed, as the page gets it.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum Error {
    /// The database could not be read or written.
    Storage(String),
    /// The saved settings are not what this version wrote; saving replaces them.
    Corrupt,
    /// Something is to be loaded into the game, which needs the app elevated
    /// (`elevation_restart`).
    NotElevated,
    /// The game runs already.
    AlreadyRunning,
    /// A launch is under way.
    Launching,
    /// No game path is saved, or the file is not the game.
    NoGame(String),
    /// The game was not started from here, so it is not ended from here.
    NotLaunched,
    /// A file the launch needs was not brought in; which one.
    Content(String),
    /// The installed game's version has no Island DLL; the ones there are listed.
    IslandUnsupported {
        installed: String,
        available: Vec<String>,
    },
    /// The BBS account could not sign the game in.
    Account(String),
    /// Something this version does not do; what.
    NotSupported(String),
    Failed(String),
}

impl Error {
    fn to_string_view(&self) -> String {
        match self {
            Self::NoGame(message) | Self::Account(message) | Self::Failed(message) => {
                message.clone()
            }
            Self::NotSupported(message) => message.clone(),
            Self::Content(what) => format!("missing {what}"),
            other => format!("{other:?}"),
        }
    }
}

impl From<SettingsError> for Error {
    fn from(err: SettingsError) -> Self {
        match err {
            SettingsError::Storage(message) => Self::Storage(message),
            SettingsError::Corrupt => Self::Corrupt,
        }
    }
}

impl From<anyhow::Error> for Error {
    fn from(err: anyhow::Error) -> Self {
        Self::Failed(format!("{err:#}"))
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Self::Failed(err.to_string())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemeView {
    pub id: &'static str,
    pub label: &'static str,
    pub is_oversea: bool,
}

impl From<&'static Scheme> for SchemeView {
    fn from(scheme: &'static Scheme) -> Self {
        Self {
            id: scheme.id,
            label: scheme.label,
            is_oversea: scheme.is_oversea,
        }
    }
}

/// What the game's folder says, as the page gets it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub exe_path: PathBuf,
    pub game_dir: PathBuf,
    pub is_oversea: bool,
    pub channel: i32,
    pub sub_channel: i32,
    pub config_version: Option<String>,
    pub script_version: Option<String>,
    /// `None` when the two versions disagree: a game mid-update.
    pub installed_version: Option<String>,
}

impl From<&GameInfo> for GameView {
    fn from(info: &GameInfo) -> Self {
        Self {
            exe_path: info.exe_path.clone(),
            game_dir: info.game_dir.clone(),
            is_oversea: info.is_oversea,
            channel: info.channel,
            sub_channel: info.sub_channel,
            config_version: info.config_version.clone(),
            script_version: info.script_version.clone(),
            installed_version: info.installed_version.clone(),
        }
    }
}

/// The game's state.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    /// Unknown until the first successful scan.
    pub running: Option<bool>,
    pub pid: u32,
    /// Unix milliseconds of the oldest game process.
    pub started_at: Option<u64>,
    pub launching: bool,
    /// Whether the running game was started from here.
    pub launched_here: bool,
    /// The Island DLL's state; 0 when it is not loaded or not initialized.
    pub island_state: u32,
    pub message: String,
    pub elevated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchView {
    pub config: LaunchConfig,
    pub game: Option<GameView>,
    pub game_error: Option<String>,
    pub schemes: Vec<SchemeView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOutcome {
    pub pid: u32,
    /// Whether the game runs with the Island enhancements or a plugin.
    pub injected: bool,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|passed| passed.as_millis() as u64)
        .unwrap_or(0)
}

fn client_for(oversea: bool) -> Client {
    if oversea { Client::Global } else { Client::Cn }
}

/// Checks that `path` is the game (name, data folder, signature) and reads
/// its folder.
fn validate_game(path: &Path) -> Result<GameInfo, Error> {
    let oversea = path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(game::OVERSEAS_EXE));
    client_for(oversea)
        .validate(path)
        .map_err(|_| Error::NoGame(format!("{} is not the game", path.display())))?;
    GameInfo::read(path).map_err(Error::from)
}

fn scan() -> Option<Vec<Running>> {
    win::capture::find_processes(&GAME_PROCESSES, &mut Vec::new())
}

fn status(inner: &Inner, processes: Option<&[Running]>) -> GameStatus {
    // Without a scan the game this app started is still trusted.
    let run_alive = inner.run.as_ref().is_some_and(|run| {
        processes.is_none_or(|ps| ps.is_empty() || ps.iter().any(|found| found.pid == run.pid))
    });
    let oldest = processes.and_then(|ps| {
        ps.iter()
            .min_by_key(|found| found.started_ms.unwrap_or(u64::MAX))
    });
    let run = inner.run.as_ref().filter(|_| run_alive);
    GameStatus {
        running: processes
            .map(|ps| !ps.is_empty() || run_alive)
            .or(run_alive.then_some(true)),
        pid: run.map_or(oldest.map_or(0, |found| found.pid), |run| run.pid),
        started_at: run
            .map(|run| run.started_at)
            .or_else(|| oldest.and_then(|found| found.started_ms)),
        launching: inner.launching,
        launched_here: run.is_some(),
        island_state: run.map_or(0, |run| run.island_state),
        message: run.map_or(String::new(), |run| run.message.clone()),
        elevated: win::grant::elevated(),
    }
}

fn emit_status(app: &AppHandle, inner: &Mutex<Inner>) {
    let status = status(
        &inner.lock().unwrap_or_else(|e| e.into_inner()),
        scan().as_deref(),
    );
    if let Err(err) = app.emit(CHANGED, status) {
        tracing::warn!(%err, "the game status event was not delivered");
    }
}

fn set_message(inner: &Arc<Mutex<Inner>>, message: &str) {
    let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(run) = guard.run.as_mut() {
        run.message = message.to_owned();
    }
}

/// The saved settings and the game's folder, for the page.
#[tauri::command]
pub async fn toolbox_launch_settings_get(
    toolbox: State<'_, ToolboxLaunch>,
    storage: State<'_, Storage>,
) -> Result<LaunchView, Error> {
    let config = toolbox.config(&storage)?;
    Ok(toolbox.view(&config))
}

/// Saves the settings. While the game runs, the Autopickup plugin rereads its
/// config every second, so the new list reaches it without a restart.
#[tauri::command]
pub async fn toolbox_launch_settings_save(
    toolbox: State<'_, ToolboxLaunch>,
    storage: State<'_, Storage>,
    mut config: LaunchConfig,
) -> Result<LaunchView, Error> {
    config.launch.sanitize();
    toolbox.save_config(&storage, &config)?;
    let running = toolbox.lock().run.is_some();
    let autopickup = toolbox.content.autopickup();
    if running
        && config.launch.autopickup_enabled
        && let Some(dll) = autopickup.as_deref()
        && let dir = dll.parent().unwrap_or(dll)
        && let Err(err) = game::write_autopickup_config(dir, &config.launch)
    {
        tracing::warn!(%err, "the Autopickup config was not synced");
    }
    Ok(toolbox.view(&config))
}

/// Finds the game: through Unity's log, then the paths confirmed on the
/// launcher page; the first that passes the check is saved.
#[tauri::command]
pub async fn toolbox_game_locate(
    toolbox: State<'_, ToolboxLaunch>,
    storage: State<'_, Storage>,
    launcher: State<'_, Launcher>,
) -> Result<Option<GameView>, Error> {
    let mut config = toolbox.config(&storage)?;
    let mut candidates: Vec<PathBuf> = game::auto_locate_game().into_iter().collect();
    candidates.extend(launcher.known_game(Client::Cn));
    candidates.extend(launcher.known_game(Client::Global));
    // The signature check reads the whole file.
    let found = tauri::async_runtime::spawn_blocking(move || {
        candidates
            .into_iter()
            .find_map(|candidate| validate_game(&candidate).ok())
    })
    .await
    .map_err(|err| Error::Failed(err.to_string()))?;
    let Some(info) = found else {
        return Ok(None);
    };
    config.game_path = info.exe_path.clone();
    toolbox.save_config(&storage, &config)?;
    Ok(Some(GameView::from(&info)))
}

/// Lets the user pick the game's exe; a file that is not the game is refused.
#[tauri::command]
pub async fn toolbox_game_choose(
    app: AppHandle,
    toolbox: State<'_, ToolboxLaunch>,
    storage: State<'_, Storage>,
) -> Result<Option<GameView>, Error> {
    let mut dialog = app
        .dialog()
        .file()
        .add_filter("Genshin Impact", &["exe"])
        .set_title("YuanShen.exe / GenshinImpact.exe");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(file) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = file
        .into_path()
        .map_err(|_| Error::NoGame("that is not a file".to_owned()))?;
    toolbox_game_set_path(app, toolbox, storage, path)
        .await
        .map(Some)
}

/// Takes the game's exe from the page, after the same check a picked one gets.
#[tauri::command]
pub async fn toolbox_game_set_path(
    _app: AppHandle,
    toolbox: State<'_, ToolboxLaunch>,
    storage: State<'_, Storage>,
    path: PathBuf,
) -> Result<GameView, Error> {
    let info = tauri::async_runtime::spawn_blocking(move || validate_game(&path))
        .await
        .map_err(|err| Error::Failed(err.to_string()))??;
    let mut config = toolbox.config(&storage)?;
    config.game_path = info.exe_path.clone();
    toolbox.save_config(&storage, &config)?;
    Ok(GameView::from(&info))
}

/// The game's state right now.
#[tauri::command]
pub async fn toolbox_game_status(toolbox: State<'_, ToolboxLaunch>) -> Result<GameStatus, Error> {
    let processes = tauri::async_runtime::spawn_blocking(scan)
        .await
        .map_err(|err| Error::Failed(err.to_string()))?;
    let inner = toolbox.lock();
    Ok(status(&inner, processes.as_deref()))
}

/// Ends the game this app started.
#[tauri::command]
pub async fn toolbox_game_stop(
    app: AppHandle,
    toolbox: State<'_, ToolboxLaunch>,
) -> Result<(), Error> {
    let inner = Arc::clone(&toolbox.inner);
    tauri::async_runtime::spawn_blocking(move || {
        let pid = {
            let guard = inner.lock().unwrap_or_else(|e| e.into_inner());
            match &guard.run {
                Some(run) => run.pid,
                None => return Err(Error::NotLaunched),
            }
        };
        match win::process::terminate(pid) {
            Ok(()) => {
                set_message(&inner, "Ending the game was asked");
                tracing::info!(pid, "toolbox asked to end the game");
                Ok(())
            }
            // Gone already, or not ours to end anymore.
            Err(_) if win::process::exited(pid, Duration::ZERO) => Ok(()),
            Err(err) => Err(Error::Failed(format!("ending the game: {err}"))),
        }
    })
    .await
    .map_err(|err| Error::Failed(err.to_string()))??;
    emit_status(&app, &toolbox.inner);
    Ok(())
}

/// The files the launch needs, and where they are looked for.
#[tauri::command]
pub async fn toolbox_content_status(
    toolbox: State<'_, ToolboxLaunch>,
) -> Result<content::ContentStatus, Error> {
    Ok(toolbox.content.status())
}

/// Lets the user pick a folder with the FullTrust helper, the Island DLL or
/// the plugins, and copies them into the content folder.
#[tauri::command]
pub async fn toolbox_content_import(
    app: AppHandle,
    toolbox: State<'_, ToolboxLaunch>,
) -> Result<content::ContentStatus, Error> {
    let mut dialog = app.dialog().file().set_title("content_delivery");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(folder) = dialog.blocking_pick_folder() else {
        return Ok(toolbox.content.status());
    };
    let path = folder
        .into_path()
        .map_err(|_| Error::Failed("that is not a folder".to_owned()))?;
    let content = toolbox.content.clone();
    let copied = content
        .import_from(&path)
        .map_err(|err| Error::Failed(format!("copying the content: {err}")))?;
    tracing::info!(copied, "toolbox content brought in");
    Ok(toolbox.content.status())
}

/// What the launch works with once the game's folder is read.
struct Prepared {
    info: GameInfo,
    scheme: Option<&'static Scheme>,
}

/// Reads the game's folder for the launch: the saved path, or the scheme's
/// client next to it. Switching between the China and overseas clients needs
/// the other client's files, which this does not download.
fn prepare(path: &Path, scheme_id: &str) -> Result<Prepared, Error> {
    if path.as_os_str().is_empty() {
        return Err(Error::NoGame("no game path is saved".to_owned()));
    }
    let scheme = game::scheme_by_id(scheme_id);
    let mut exe = path.to_path_buf();
    if !exe.is_file()
        && let Some(scheme) = scheme
        && let Some(dir) = path.parent()
    {
        let candidate = game::exe_for_dir(dir, scheme.is_oversea);
        if candidate.is_file() {
            exe = candidate;
        }
    }
    let mut info = validate_game(&exe)?;
    if let Some(scheme) = scheme {
        if info.is_oversea != scheme.is_oversea {
            return Err(Error::NotSupported(
                "switching between the China and the overseas game".to_owned(),
            ));
        }
        if let Some(sibling) = game::exe_for_scheme(&exe, scheme) {
            exe = sibling;
            info = validate_game(&exe)?;
        }
    }
    Ok(Prepared { info, scheme })
}

/// Starts the game with the saved settings. What can fail before the game
/// exists comes first (the channel SDK, the login ticket); the game itself is
/// started last, and what is loaded into it right after.
#[tauri::command]
pub async fn toolbox_game_launch(
    app: AppHandle,
    toolbox: State<'_, ToolboxLaunch>,
    storage: State<'_, Storage>,
) -> Result<LaunchOutcome, Error> {
    let config = toolbox.config(&storage)?;
    let inner = Arc::clone(&toolbox.inner);
    let (path, scheme_id) = (config.game_path.clone(), config.launch.scheme.clone());
    let prepared = {
        let inner = Arc::clone(&inner);
        tauri::async_runtime::spawn_blocking(move || {
            {
                let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
                if guard.launching {
                    return Err(Error::Launching);
                }
                if scan().is_some_and(|ps| !ps.is_empty()) {
                    return Err(Error::AlreadyRunning);
                }
                guard.launching = true;
            }
            let prepared = prepare(&path, &scheme_id);
            if prepared.is_err() {
                inner.lock().unwrap_or_else(|e| e.into_inner()).launching = false;
            }
            prepared
        })
        .await
        .map_err(|err| Error::Failed(err.to_string()))??
    };
    let Prepared { info, scheme } = prepared;
    let before = async {
        if let Some(scheme) = scheme {
            ensure_channel_sdk(&toolbox.client, &toolbox.dir, &info, scheme).await?;
        }
        let ticket = if config.launch.use_hoyolab_account
            && scheme.is_none_or(|scheme| !scheme.is_bilibili())
        {
            Some(create_ticket(&toolbox.client, &storage, info.is_oversea).await?)
        } else {
            None
        };
        Ok::<_, Error>(ticket)
    }
    .await;
    let ticket = match before {
        Ok(ticket) => ticket,
        Err(err) => {
            inner.lock().unwrap_or_else(|e| e.into_inner()).launching = false;
            return Err(err);
        }
    };
    let joined = {
        let inner = Arc::clone(&inner);
        let app = app.clone();
        let files = Files {
            dir: toolbox.dir.clone(),
            content: toolbox.content.clone(),
        };
        tauri::async_runtime::spawn_blocking(move || {
            start(
                &app,
                &inner,
                &config,
                &info,
                scheme,
                ticket.as_deref(),
                &files,
            )
        })
        .await
    };
    let started = match joined {
        Ok(started) => started,
        // A panic on the way: the game may or may not run, but the page must
        // be able to ask again.
        Err(err) => {
            inner.lock().unwrap_or_else(|e| e.into_inner()).launching = false;
            Err(Error::Failed(err.to_string()))
        }
    };
    emit_status(&app, &inner);
    started
}

/// A BBS `login_auth_ticket` for the selected role, which signs the game in.
async fn create_ticket(client: &Http, storage: &Storage, oversea: bool) -> Result<String, Error> {
    let (account, role) =
        toolbox_auth::with_db(storage, toolbox_auth::signed_in).map_err(account_error)?;
    if role.region.starts_with("os_") != oversea {
        return Err(Error::Account(
            "the selected BBS role is on the other region".to_owned(),
        ));
    }
    hoyolab::create_auth_ticket(client, &account, &role)
        .await
        .map_err(account_error)
}

fn account_error(err: AuthError) -> Error {
    match err {
        AuthError::NotLoggedIn => Error::Account("no BBS account is signed in".to_owned()),
        AuthError::NoRole => Error::Account("the BBS account has no Genshin role".to_owned()),
        AuthError::LoginExpired => {
            Error::Account("the BBS sign-in expired; sign in again".to_owned())
        }
        other => Error::Account(format!("{other:?}")),
    }
}

/// The window an elevation prompt belongs to.
fn owner(app: &AppHandle) -> Option<isize> {
    app.get_webview_window("main")?
        .hwnd()
        .ok()
        .map(|hwnd| hwnd.0 as isize)
}

/// Starts the game plainly, as the launcher page does: Windows starts it and
/// asks for the administrator's rights the game wants; running elevated, the
/// app starts it itself after holding and checking the file.
fn start_plain(app: &AppHandle, exe: &Path, args: &str, oversea: bool) -> Result<u32, Error> {
    if !win::grant::elevated() {
        return win::capture::open_game_with(exe, args, owner(app)).map_err(|err| match err {
            win::ElevateError::Declined => {
                Error::Failed("the elevation prompt was declined".to_owned())
            }
            win::ElevateError::Failed(err) => Error::Failed(format!("starting the game: {err}")),
        });
    }
    // `_held` keeps the file the same from the check to the start.
    let (_held, exe) = win::grant::hold(exe)?;
    client_for(oversea)
        .validate(&exe)
        .map_err(|_| Error::NoGame("the file is not the game".to_owned()))?;
    // No argument holds a space (numbers, PC or ANDROID, key=value), so the
    // game splits this command line as Windows would.
    let mut game = Command::new(&exe);
    game.args(args.split(' ').filter(|arg| !arg.is_empty()));
    if let Some(dir) = exe.parent() {
        game.current_dir(dir);
    }
    game.spawn()
        .map(|child| child.id())
        .map_err(|err| Error::Failed(format!("starting the game: {err}")))
}

fn fulltrust_error(err: FulltrustError) -> Error {
    match err {
        FulltrustError::NotElevated => Error::NotElevated,
        FulltrustError::NotRunning(err) => {
            Error::Failed(format!("the FullTrust helper did not answer: {err}"))
        }
        FulltrustError::Refused(message) => Error::Failed(message),
        FulltrustError::Protocol(message) => {
            Error::Failed(format!("the FullTrust helper: {message}"))
        }
        FulltrustError::Start(err) => Error::Failed(format!("starting the helper: {err}")),
    }
}

/// Loads the Island DLL and the plugins into the suspended game through the
/// helper, then lets the game run; the shared memory for the enhancements.
fn load_into(
    client: &mut FullTrustClient,
    info: &GameInfo,
    settings: &LaunchSettings,
    island_dll: Option<&Path>,
    autopickup: Option<&Path>,
    display_cd: Option<&Path>,
) -> Result<Option<IslandShared>, Error> {
    let mut island = None;
    if let Some(dll) = island_dll {
        // Before the DLL loads, so it finds its settings in place.
        let shared = IslandShared::create(settings, info.is_oversea)
            .map_err(|err| Error::Failed(format!("the enhancements' shared memory: {err}")))?;
        client
            .load_library("Island", &dll.to_string_lossy())
            .map_err(fulltrust_error)?;
        island = Some(shared);
    }
    if let Some(dll) = autopickup {
        game::write_autopickup_config(dll.parent().context("a DLL has a folder")?, settings)?;
        client
            .load_library("Autopickup::Autopickup.dll", &dll.to_string_lossy())
            .map_err(fulltrust_error)?;
    }
    if let Some(dll) = display_cd {
        game::write_display_cd_config(dll.parent().context("a DLL has a folder")?, settings)?;
        client
            .load_library("DisplayCD::DisplayCD.dll", &dll.to_string_lossy())
            .map_err(fulltrust_error)?;
    }
    client.resume_main_thread().map_err(fulltrust_error)?;
    Ok(island)
}

/// Starts the game through the FullTrust helper: created suspended, the
/// enhancements and plugins loaded, then running. The helper needs the app
/// elevated, as it inherits this app's token.
fn start_injected(
    exe: &Path,
    args: &str,
    info: &GameInfo,
    settings: &LaunchSettings,
    dir: &Path,
    content: &Content,
) -> Result<(u32, Option<IslandShared>), Error> {
    if !win::grant::elevated() {
        return Err(Error::NotElevated);
    }
    let helper = content
        .fulltrust()
        .ok_or_else(|| Error::Content(content::HELPER_EXE.to_owned()))?;
    let island_dll =
        if settings.island_enabled {
            Some(content.island(info.installed_version.as_deref()).map_err(
                |lookup| match lookup {
                    content::IslandLookup::Missing => Error::Content(
                        "Snap.Hutao.Remastered.UnlockerIsland_<version>.dll".to_owned(),
                    ),
                    content::IslandLookup::Unsupported {
                        installed,
                        available,
                    } => Error::IslandUnsupported {
                        installed,
                        available,
                    },
                },
            )?)
        } else {
            None
        };
    let autopickup = if settings.autopickup_enabled {
        Some(
            content
                .autopickup()
                .ok_or_else(|| Error::Content(content::AUTO_PICKUP_DLL.to_owned()))?,
        )
    } else {
        None
    };
    let display_cd = if settings.skill_cd_enabled {
        Some(
            content
                .display_cd()
                .ok_or_else(|| Error::Content(content::DISPLAY_CD_DLL.to_owned()))?,
        )
    } else {
        None
    };
    let exe_text = exe.to_string_lossy().into_owned();
    let game_dir = info.game_dir.to_string_lossy().into_owned();
    tracing::info!(
        island = island_dll.is_some(),
        autopickup = autopickup.is_some(),
        skill_cd = display_cd.is_some(),
        "starting the game through the FullTrust helper"
    );
    let mut client = FullTrustClient::start_and_connect(&helper, dir).map_err(fulltrust_error)?;
    client
        .create(&exe_text, args, &game_dir)
        .map_err(fulltrust_error)?;
    let pid = client.start_process().map_err(fulltrust_error)?;
    // The game exists now, suspended: a failure must not leave it so.
    match load_into(
        &mut client,
        info,
        settings,
        island_dll.as_deref(),
        autopickup.as_deref(),
        display_cd.as_deref(),
    ) {
        Ok(island) => Ok((pid, island)),
        Err(err) => {
            let _ = win::process::terminate(pid);
            Err(err)
        }
    }
}

/// Starts the game and everything that goes with it, on a blocking thread.
fn start(
    app: &AppHandle,
    inner: &Arc<Mutex<Inner>>,
    config: &LaunchConfig,
    info: &GameInfo,
    scheme: Option<&'static Scheme>,
    ticket: Option<&str>,
    files: &Files,
) -> Result<LaunchOutcome, Error> {
    let settings = &config.launch;
    let exe = &info.exe_path;
    let (dir, content) = (files.dir.as_path(), &files.content);
    if let Some(scheme) = scheme {
        game::apply_scheme_config(&info.game_dir, scheme)?;
    }
    game::backup_config(dir, info);
    let args = game::build_command_line(settings, ticket);
    // The ticket makes the game overwrite its saved login; keep it for the run.
    let saved_login = (settings.use_hoyolab_account && ticket.is_some())
        .then(|| registry::snapshot(info.is_oversea))
        .flatten();
    let started = if settings.injects() {
        start_injected(exe, &args, info, settings, dir, content)
    } else {
        start_plain(app, exe, &args, info.is_oversea).map(|pid| (pid, None))
    };
    match started {
        Ok((pid, island)) => {
            let injected = island.is_some();
            {
                let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
                guard.launching = false;
                guard.run = Some(Run {
                    pid,
                    started_at: now_ms(),
                    island_state: 0,
                    message: "The game started".to_owned(),
                });
            }
            tracing::info!(pid, injected, "toolbox started the game");
            let watcher = Arc::clone(inner);
            let handle = app.clone();
            let initial = settings.clone();
            let oversea = info.is_oversea;
            std::thread::spawn(move || {
                watch(handle, watcher, pid, island, initial, oversea, saved_login)
            });
            spawn_extras(pid, config);
            Ok(LaunchOutcome { pid, injected })
        }
        Err(err) => {
            if saved_login
                .as_ref()
                .is_some_and(|saved| !registry::restore(info.is_oversea, saved))
            {
                tracing::warn!("the game's saved login could not be put back");
            }
            inner.lock().unwrap_or_else(|e| e.into_inner()).launching = false;
            tracing::warn!(error = %err.to_string_view(), "toolbox could not start the game");
            Err(err)
        }
    }
}

/// Follows the game: keeps the enhancements' settings current (the page may
/// change them meanwhile) and reports their state; puts the saved login back
/// and clears the run when the game exits.
fn watch(
    app: AppHandle,
    inner: Arc<Mutex<Inner>>,
    pid: u32,
    island: Option<IslandShared>,
    settings: LaunchSettings,
    oversea: bool,
    saved_login: Option<RegValue<'static>>,
) {
    let mut env = island
        .as_ref()
        .map(|_| IslandEnvironment::new(&settings, oversea));
    let mut bad_state = 0u32;
    while !win::process::exited(pid, Duration::from_millis(500)) {
        let Some(shared) = island.as_ref() else {
            continue;
        };
        let current = {
            let guard = inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.run.as_ref().is_none_or(|run| run.pid != pid) {
                return;
            }
            guard
                .config
                .as_ref()
                .map(|config| config.launch.clone())
                .unwrap_or_else(|_| settings.clone())
        };
        let Some(env) = env.as_mut() else {
            continue;
        };
        let state = shared.update(env, &current, pid);
        let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(run) = guard.run.as_mut().filter(|run| run.pid == pid) {
            run.island_state = state;
            // States 0 and 3 mean the DLL did not initialize; say so after
            // five seconds, so a slow start is not reported.
            bad_state = if state == 0 || state == 3 {
                bad_state + 1
            } else {
                0
            };
            if bad_state == 10 {
                run.message =
                    "The enhancements did not initialize; start the game again".to_owned();
            }
        }
    }
    if saved_login
        .as_ref()
        .is_some_and(|saved| !registry::restore(oversea, saved))
    {
        tracing::warn!("the game's saved login could not be put back");
    }
    {
        let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.run.as_ref().is_some_and(|run| run.pid == pid) {
            guard.run = None;
        }
    }
    tracing::info!(pid, "the game the toolbox started exited");
    emit_status(&app, &inner);
}

/// Opens a file or a link the way the user's shell would: elevated, through
/// the desktop's Explorer, so nothing else runs elevated.
fn open_as_user(target: &str) -> bool {
    if win::grant::elevated() {
        win::shell::execute(target, "").is_ok()
    } else {
        win::process::open_target(target)
    }
}

/// Starts a program `delay` seconds from now, when it is there.
fn open_later(target: String, delay: u32) {
    if target.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        if delay > 0 {
            std::thread::sleep(Duration::from_secs(u64::from(delay)));
        }
        if Path::new(&target).is_file() && !open_as_user(&target) {
            tracing::warn!("a program to start with the game did not open");
        }
    });
}

/// BetterGI attaches to the game's window: it waits for the window (while
/// the game runs, up to three minutes), then starts, from its own path or
/// through its `bettergi://start` link.
fn bettergi(pid: u32, path: String) {
    std::thread::spawn(move || {
        let deadline = SystemTime::now() + Duration::from_secs(180);
        while !win::process::has_visible_window(pid) {
            if win::process::exited(pid, Duration::from_millis(300))
                || SystemTime::now() >= deadline
            {
                tracing::warn!("BetterGI did not start: the game's window did not appear");
                return;
            }
        }
        let target = if path.is_empty() {
            "bettergi://start".to_owned()
        } else if Path::new(&path).is_file() {
            path
        } else {
            tracing::warn!("BetterGI is not at the saved path; starting it through its link");
            "bettergi://start".to_owned()
        };
        if !open_as_user(&target) {
            tracing::warn!("BetterGI did not start");
        }
    });
}

/// The advanced start, the delayed programs and BetterGI, each on its own
/// thread.
fn spawn_extras(pid: u32, config: &LaunchConfig) {
    if config.advanced_start_enabled {
        open_later(config.advanced_start_program.trim().to_owned(), 0);
    }
    if config.delayed_on_game_launch {
        for program in &config.delayed_programs {
            open_later(program.path.trim().to_owned(), program.delay_seconds);
        }
    }
    if config.launch.bettergi_enabled {
        bettergi(pid, config.launch.bettergi_path.trim().to_owned());
    }
}

/// The Bilibili channel's SDK, which the game loads only on that channel:
/// the other channels' leftovers go; on Bilibili the package is fetched from
/// miHoYo's API once, cached by checksum, and unpacked into the game folder.
async fn ensure_channel_sdk(
    client: &Http,
    dir: &Path,
    info: &GameInfo,
    scheme: &Scheme,
) -> Result<(), Error> {
    let remove_sdk = |game_dir: &Path| {
        for data in ["YuanShen_Data", "GenshinImpact_Data"] {
            let plugins = game_dir.join(data).join("Plugins");
            for file in [
                "PCGameSDK.dll",
                "EOSSDK-Win64-Shipping.dll",
                "PluginEOSSDK.dll",
            ] {
                let _ = std::fs::remove_file(plugins.join(file));
            }
            let _ = std::fs::remove_dir_all(plugins.join("BLPlatform64"));
        }
        let _ = std::fs::remove_file(game_dir.join("sdk_pkg_version"));
    };
    if !scheme.is_bilibili() {
        remove_sdk(&info.game_dir);
        return Ok(());
    }
    let sdk = info
        .game_dir
        .join("YuanShen_Data")
        .join("Plugins")
        .join("PCGameSDK.dll");
    if sdk.is_file() {
        return Ok(());
    }
    let url = format!(
        "https://hyp-api.mihoyo.com/hyp/hyp-connect/api/getGameChannelSDKs?channel={}&game_ids%5B%5D={}&launcher_id={}&sub_channel={}",
        scheme.channel, scheme.game_id, scheme.launcher_id, scheme.sub_channel
    );
    let value = get_json(client, &url).await?;
    let retcode = value.get("retcode").and_then(serde_json::Value::as_i64);
    if retcode != Some(0) {
        return Err(Error::Failed(format!(
            "the channel package list: retcode {}",
            retcode.unwrap_or(-1)
        )));
    }
    let field = |key: &str| {
        value
            .pointer("/data/game_channel_sdks/0/channel_sdk_pkg")
            .and_then(|pkg| pkg.get(key))
            .and_then(|item| match item {
                serde_json::Value::String(text) => Some(text.clone()),
                serde_json::Value::Number(number) => Some(number.to_string()),
                _ => None,
            })
    };
    let pkg_url = field("url")
        .filter(|url| !url.is_empty())
        .ok_or_else(|| Error::Failed("the channel package list names no package".to_owned()))?;
    let expected_md5 = field("md5").unwrap_or_default().to_ascii_lowercase();
    let expected_size = field("size")
        .and_then(|size| size.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let cache = dir.join("ServerCache").join("ChannelSDK");
    std::fs::create_dir_all(&cache)?;
    let name = if expected_md5.is_empty() {
        "bilibili-sdk.zip".to_owned()
    } else {
        format!("{expected_md5}.zip")
    };
    let zip = cache.join(name);
    let cached = zip
        .metadata()
        .is_ok_and(|meta| expected_size == 0 || meta.len() == expected_size)
        && (expected_md5.is_empty()
            || md5_file(&zip).is_ok_and(|actual| actual.eq_ignore_ascii_case(&expected_md5)));
    if !cached {
        download_to(client, &pkg_url, &zip).await?;
        let check = zip.metadata().map(|meta| meta.len()).unwrap_or(0);
        let size_ok = expected_size == 0 || check == expected_size;
        let md5_ok = expected_md5.is_empty()
            || md5_file(&zip).is_ok_and(|actual| actual.eq_ignore_ascii_case(&expected_md5));
        if !size_ok || !md5_ok {
            let _ = std::fs::remove_file(&zip);
            return Err(Error::Failed(
                "the downloaded channel package does not match its checksum".to_owned(),
            ));
        }
    }
    remove_sdk(&info.game_dir);
    let zip = zip.clone();
    let target = info.game_dir.clone();
    tauri::async_runtime::spawn_blocking(move || extract_zip(&zip, &target))
        .await
        .map_err(|err| Error::Failed(err.to_string()))??;
    if !sdk.is_file() {
        return Err(Error::Failed(
            "the channel package holds no PCGameSDK.dll".to_owned(),
        ));
    }
    Ok(())
}

async fn get_json(client: &Http, url: &str) -> Result<serde_json::Value, Error> {
    let mut response = client
        .get(url)
        .header("User-Agent", crate::user_agent::moongazer())
        .send()
        .await
        .map_err(|err| Error::Failed(format!("the channel package list: {}", err.without_url())))?;
    if !response.status().is_success() {
        return Err(Error::Failed(format!(
            "the channel package list: status {}",
            response.status()
        )));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if bytes.len() + chunk.len() > (1 << 20) {
            return Err(Error::Failed(
                "the channel package list is too large".to_owned(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes)
        .map_err(|err| Error::Failed(format!("the channel package list: {err}")))
}

fn request_error(err: reqwest::Error) -> Error {
    Error::Failed(err.without_url().to_string())
}

/// Downloads `url` into `target`, through a `.download` file.
async fn download_to(client: &Http, url: &str, target: &Path) -> Result<(), Error> {
    let mut response = client
        .get(url)
        .header("User-Agent", crate::user_agent::moongazer())
        .send()
        .await
        .map_err(|err| Error::Failed(format!("the channel package: {}", err.without_url())))?;
    if !response.status().is_success() {
        return Err(Error::Failed(format!(
            "the channel package: status {}",
            response.status()
        )));
    }
    let tmp = target.with_extension("download");
    let mut file = File::create(&tmp)?;
    let mut total = 0u64;
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        total += chunk.len() as u64;
        if total > MAX_SDK_BYTES {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::Failed("the channel package is too large".to_owned()));
        }
        file.write_all(&chunk)?;
    }
    drop(file);
    if target.exists() {
        std::fs::remove_file(target)?;
    }
    std::fs::rename(&tmp, target)?;
    Ok(())
}

fn md5_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Md5::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Unpacks a zip into `target`, skipping entries that would leave it.
fn extract_zip(zip: &Path, target: &Path) -> anyhow::Result<()> {
    let file = File::open(zip)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|err| anyhow::anyhow!("{}: {err}", zip.display()))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let out = target.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut output = File::create(&out)?;
        io::copy(&mut entry, &mut output)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(pid: u32, started: Option<u64>) -> Running {
        Running {
            pid,
            name: "YuanShen.exe".to_owned(),
            started_ms: started,
        }
    }

    #[test]
    fn the_status_follows_the_scan_and_the_game_started_here() {
        let mut inner = Inner {
            config: Ok(LaunchConfig::default()),
            launching: false,
            run: None,
        };
        let idle = status(&inner, Some(&[] as &[Running]));
        assert_eq!(
            (idle.running, idle.pid, idle.launched_here),
            (Some(false), 0, false)
        );
        assert_eq!(status(&inner, None).running, None);
        let found = [game(20, Some(500)), game(10, Some(700))];
        let running = status(&inner, Some(&found));
        assert_eq!((running.pid, running.started_at), (20, Some(500)));
        assert!(!running.launched_here);
        inner.run = Some(Run {
            pid: 10,
            started_at: 600,
            island_state: 2,
            message: "The game started".to_owned(),
        });
        let ours = status(&inner, Some(&found));
        assert_eq!(
            (ours.pid, ours.started_at, ours.island_state),
            (10, Some(600), 2)
        );
        assert!(ours.launched_here && ours.running == Some(true));
        // The game this app started is trusted when a scan fails or lost it.
        assert_eq!(status(&inner, None).pid, 10);
        assert!(status(&inner, Some(&[] as &[Running])).launched_here);
        inner.launching = true;
        assert!(status(&inner, Some(&[] as &[Running])).launching);
    }

    #[test]
    fn without_a_saved_path_nothing_is_read() {
        assert!(matches!(
            prepare(Path::new(""), "cn-official"),
            Err(Error::NoGame(_))
        ));
        assert!(SCHEMES.iter().all(|scheme| {
            game::scheme_by_id(scheme.id).is_some_and(|found| found.is_oversea == scheme.is_oversea)
        }));
        assert_eq!(
            SCHEMES.iter().filter(|scheme| scheme.is_bilibili()).count(),
            1
        );
    }
}
