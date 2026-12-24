// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Tagpress: design and print labels that scan.
pub mod commands;
pub mod core;
pub mod db;
pub mod engine;
pub mod error;
pub mod platform;

use commands::App;
use core::text::Fonts;
use error::{AppError, Res};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use tauri::http::{HeaderValue, Request, Response, StatusCode};
use tauri::{Emitter, Manager};

/// Set both to switch on update checks.
const UPDATE_ENDPOINT: &str = "";
const UPDATE_PUBLIC_KEY: &str = "";

pub fn updates_enabled() -> bool {
    !UPDATE_ENDPOINT.is_empty() && !UPDATE_PUBLIC_KEY.is_empty()
}

/// `/asset/{id}` is a picture from the library, `/proof/{id}` one as black dots.
fn picture(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let mut parts = req.uri().path().trim_matches('/').split('/');
    let (kind, id) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit());
    let body = app.try_state::<Arc<App>>().filter(|_| plain).and_then(|a| match kind {
        "asset" => a.db.asset(id).ok().flatten().map(|x| x.1),
        "proof" => a.proofs.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned(),
        _ => None,
    });
    let found = body.is_some();
    let mut r = Response::new(body.unwrap_or_default());
    if !found {
        *r.status_mut() = StatusCode::NOT_FOUND;
        return r;
    }
    r.headers_mut().insert("Content-Type", HeaderValue::from_static("image/png"));
    // The id names the content, so it never changes.
    r.headers_mut().insert("Cache-Control", HeaderValue::from_static("max-age=31536000, immutable"));
    r
}

fn files<'a>(args: impl Iterator<Item = &'a String>) -> Vec<String> {
    args.skip(1).filter(|a| a.to_lowercase().ends_with(".tagpress") && std::path::Path::new(a).is_absolute()).cloned().collect()
}

/// The small window for daily printing.
pub fn quick_window(app: &tauri::AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(app, "quick", tauri::WebviewUrl::App("index.html?quick".into()))
        .title("Tagpress quick print")
        .inner_size(420.0, 640.0)
        .min_inner_size(360.0, 520.0)
        .decorations(false)
        .maximizable(false)
        .background_color(tauri::window::Color(0xc8, 0xa4, 0x78, 0xff))
        .build()
        .map(|_| ())
        .map_err(AppError::internal)
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = match std::env::var_os("TAGPRESS_DATA_DIR") {
        Some(d) => d.into(),
        None => app.path().app_data_dir()?,
    };
    std::fs::create_dir_all(&data_dir)?;
    let log = std::fs::File::create(data_dir.join("tagpress.log")).ok();
    let sub = tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).with_ansi(false);
    let _ = match log {
        Some(f) => sub.with_writer(Mutex::new(f)).try_init(),
        None => sub.try_init(),
    };
    let db = db::Db::open(&data_dir.join("tagpress.db")).map_err(|e| e.to_string())?;
    let args: Vec<String> = std::env::args().collect();
    app.manage(Arc::new(App {
        db,
        fonts: RwLock::new(Arc::new(Fonts::new(false))),
        pictures: Default::default(),
        sys: platform::printing(),
        proofs: Default::default(),
        stops: Default::default(),
        checked: Default::default(),
        data_dir,
        waiting: Mutex::new(files(args.iter())),
    }));
    if updates_enabled() {
        app.handle().plugin(tauri_plugin_updater::Builder::new().pubkey(UPDATE_PUBLIC_KEY).build())?;
    }
    // Reading every installed font takes a moment, so the interface does not wait for it.
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        let all = Arc::new(Fonts::new(true));
        if let Some(a) = handle.try_state::<Arc<App>>() {
            *a.fonts.write().unwrap_or_else(PoisonError::into_inner) = all;
        }
        let _ = handle.emit("fonts", ());
    });
    if args.iter().any(|a| a == "--quick") {
        quick_window(app.handle()).map_err(|e| e.to_string())?;
    }
    if let Some(w) = app.get_webview_window("main") {
        platform::snap_button(&w);
        // The interface shows the window once it has drawn; this is the safety net.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let _ = w.show();
        });
    }
    Ok(())
}

pub fn run() {
    use tauri_plugin_window_state::StateFlags;
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|a| a == "--quick") {
                let _ = quick_window(app);
                return;
            }
            commands::settings::open_main(app.clone());
            let _ = app.emit("open-files", files(args.iter()));
        }))
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol("asset", |ctx, req| picture(ctx.app_handle(), &req))
        .on_window_event(|w, e| {
            // The quick window belongs to the main one and goes with it.
            if w.label() == "main"
                && matches!(e, tauri::WindowEvent::Destroyed)
                && let Some(q) = w.app_handle().get_webview_window("quick")
            {
                let _ = q.close();
            }
        })
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::settings::boot,
            commands::settings::fonts,
            commands::settings::setting_set,
            commands::settings::export_data,
            commands::settings::restore_data,
            commands::settings::show_data_folder,
            commands::settings::show_in_folder,
            commands::settings::open_website,
            commands::settings::open_quick,
            commands::settings::open_main,
            commands::proof::proof_labels,
            commands::proof::proof_sheet,
            commands::proof::read_photo,
            commands::proof::open_source,
            commands::render::render,
            commands::render::thumbs,
            commands::render::symbol_library,
            commands::render::outline,
            commands::library::designs,
            commands::library::design_save,
            commands::library::design_delete,
            commands::library::design_restore,
            commands::library::design_export,
            commands::library::design_import,
            commands::library::starters_list,
            commands::library::starter_use,
            commands::library::stocks,
            commands::library::stock_save,
            commands::library::stock_delete,
            commands::library::assets,
            commands::library::asset_add,
            commands::library::asset_paste,
            commands::tables::tables,
            commands::tables::lines,
            commands::tables::line_ids,
            commands::tables::some_lines,
            commands::tables::table_look,
            commands::tables::table_import,
            commands::tables::table_refresh,
            commands::tables::table_new,
            commands::tables::cells_from_text,
            commands::tables::table_rename,
            commands::tables::table_delete,
            commands::tables::table_restore,
            commands::tables::table_columns,
            commands::tables::cell_set,
            commands::tables::lines_add,
            commands::tables::lines_delete,
            commands::tables::lines_design,
            commands::tables::column_values,
            commands::tables::table_export,
            commands::tables::counters,
            commands::tables::counter_save,
            commands::tables::counter_delete,
            commands::jobs::printers,
            commands::jobs::printer_save,
            commands::jobs::printer_delete,
            commands::jobs::paper,
            commands::jobs::stop_job,
            commands::jobs::check_job,
            commands::jobs::stretch,
            commands::jobs::print_job,
            commands::jobs::print_test,
            commands::jobs::export_pdf,
            commands::jobs::export_png,
            commands::jobs::history,
            commands::jobs::history_find,
            commands::jobs::history_find_save,
            commands::jobs::history_job,
            commands::jobs::history_clear,
            commands::jobs::reprint,
            commands::jobs::code_of,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = built {
        tracing::error!(%e, "startup");
        eprintln!("Tagpress could not start: {e}");
        std::process::exit(1);
    }
}
