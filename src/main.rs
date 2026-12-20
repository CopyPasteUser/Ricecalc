use ricecalc::{
    config::Settings,
    ui::{RicecalcApp, app_icon},
};
use std::{env, process::ExitCode, time::Instant};

const HELP: &str = "RiceCalc — a lightweight riceable calculator

USAGE
  ricecalc
  ricecalc --help | --version

RICEBOWL
  Export RICEBOWL_RICE=<windows10|luna|macos|phantom> to pick a skin. Without it the
  skin follows the active RiceBowl rice. RICEBOWL_COLOR_SCHEME=prefer-dark turns
  on the dark appearance while it is set to Automatic.
  Settings: ~/.config/ricecalc/config.toml
";

fn main() -> ExitCode {
    let started_at = Instant::now();
    let bench = env::var_os("RICECALC_BENCH_FIRST_FRAME").is_some_and(|v| v == "1");
    if let Some(arg) = env::args().nth(1) {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                println!("RiceCalc {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("ricecalc: unknown option {other}");
                return ExitCode::FAILURE;
            }
        }
    }
    let settings = Settings::load();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("RiceCalc")
        .with_inner_size([460.0, 620.0])
        .with_min_inner_size([320.0, 440.0])
        // Matches ricecalc.desktop, so docks and taskbars find the icon.
        .with_app_id("ricecalc");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "RiceCalc",
        options,
        Box::new(move |cc| {
            let mut app = RicecalcApp::new(&cc.egui_ctx, settings);
            if bench {
                app.enable_first_frame_bench(started_at);
            }
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ricecalc: GUI startup failed: {error}");
            ExitCode::FAILURE
        }
    }
}
