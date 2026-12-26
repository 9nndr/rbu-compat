#![forbid(unsafe_code)]

//! Native desktop frontend for Rust Bulk Uninstaller.

pub mod app;
pub mod persist;
pub mod state;
#[cfg(test)]
pub(crate) mod test_support;
pub mod theme;
pub mod ui;
mod update;
pub mod worker;

pub use app::RbuApp;

/// Opt-in tracing: silent unless `RUST_LOG` is set.
fn init_tracing() {
    let Some(raw) = std::env::var("RUST_LOG").ok() else {
        return;
    };
    use tracing_subscriber::filter::{LevelFilter, Targets};
    use tracing_subscriber::prelude::*;

    let mut filter = Targets::new().with_default(LevelFilter::ERROR);
    for directive in raw
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        if let Ok(level) = directive.parse::<LevelFilter>() {
            filter = filter.with_default(level);
        } else if let Ok(parsed) = directive.parse::<Targets>() {
            filter.extend(parsed);
        }
    }
    let _ = tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stderr)
                .with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE),
        )
        .with(filter)
        .try_init();
}

/// Run the GUI, and if it cannot start, say why instead of vanishing.
///
/// The window needs an OpenGL context. On a machine whose driver offers only an
/// old OpenGL version the first attempt fails; the bundled software OpenGL build
/// next to the exe is tried before giving up, and the reason is written to a log
/// file and shown in a message box.
pub fn run_with_diagnostics() -> ! {
    install_panic_hook();
    // The window needs OpenGL 2.0+. Where the installer dropped a software
    // OpenGL build beside the exe, load it first so the graphics driver is out
    // of the picture entirely.
    let software_gl_loaded = rbu_win32::diagnostics::preload_bundled_opengl();
    let version = env!("CARGO_PKG_VERSION");
    let when = time::OffsetDateTime::now_utc();
    let first = run();
    if first.is_ok() {
        std::process::exit(0);
    }
    let first_error = match &first {
        Ok(()) => String::new(),
        Err(error) => error.to_string(),
    };
    let mut report = String::new();
    report.push_str(&format!("RBU {version} - the window could not start\n"));
    report.push_str(&format!("when: {when}\n"));
    report.push_str(&format!("{}\n", rbu_win32::diagnostics::system_summary()));
    report.push_str(&format!("software OpenGL preloaded: {software_gl_loaded}\n"));
    report.push_str(&format!("first attempt: {first_error}\n"));

    let mut second_error = None;
    if rbu_win32::diagnostics::use_software_opengl() {
        report.push_str("second attempt: bundled software OpenGL\n");
        match run() {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                report.push_str(&format!("second attempt error: {error}\n"));
                second_error = Some(error.to_string());
            }
        }
    } else {
        report.push_str("second attempt: no bundled software OpenGL next to the exe\n");
    }

    let paths = rbu_win32::diagnostics::write_failure_log(&report);
    let log_path = paths
        .first()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "%TEMP%\\rbu-gui-error.log".to_string());
    let detail = second_error.unwrap_or(first_error);
    rbu_win32::diagnostics::show_error_box(
        "RBU",
        &format!(
            "تعذّر فتح واجهة RBU على هذا الجهاز.\n\nالسبب:\n{detail}\n\nنسخة الأوامر السطرية تعمل: rbu.exe --help\n\nتم حفظ التفاصيل في:\n{log_path}"
        ),
    );
    std::process::exit(1);
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format!(
            "RBU {} - panic\nwhen: {}\n{}\n{info}\n",
            env!("CARGO_PKG_VERSION"),
            time::OffsetDateTime::now_utc(),
            rbu_win32::diagnostics::system_summary()
        );
        let paths = rbu_win32::diagnostics::write_failure_log(&report);
        let log_path = paths
            .first()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        rbu_win32::diagnostics::show_error_box(
            "RBU",
            &format!("توقف البرنامج بشكل غير متوقع.\n\n{info}\n\n{log_path}"),
        );
        previous(info);
    }));
}

pub fn run() -> eframe::Result {
    init_tracing();
    let restore = state::restart::restore_path_from_args(std::env::args_os().skip(1))
        .and_then(|path| state::restart::load_once(&path));
    // The window is created before the engine worker exists, so its placement is
    // read here and applied to the viewport builder. The rest of the saved UI
    // state is read here too and handed to `RbuApp`, so the first frame already
    // shows the user's choices instead of waiting for the worker thread.
    let saved = state::settings::load_state(&state::settings::state_path()).state;
    let window = saved
        .window
        .and_then(state::settings::WindowPlacement::sanitized);
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/rbu-256.png"))
        .expect("bundled app icon is valid PNG");
    let size = window.map_or([1280.0, 800.0], |window| [window.width, window.height]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([960.0, 600.0])
        .with_maximized(window.is_some_and(|window| window.maximized))
        .with_decorations(false)
        .with_icon(icon);
    if let Some(window) = window {
        viewport = viewport.with_position([window.x, window.y]);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "RBU - Rust Bulk Uninstaller",
        options,
        Box::new(move |cc| Ok(Box::new(RbuApp::new(cc, restore, window, saved)))),
    )
}
