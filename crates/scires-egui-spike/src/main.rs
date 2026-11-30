//! Native binary entry point for the SciRes egui workbench spike.
//!
//! Supports `--julia`, `--julia-exe <path>`, and `--project <dir>` (plus `SCIRES_JULIA_PROJECT`);
//! defaults to standalone `EchoKernel` mode so the spike runs without an external Julia installation.

use scires_egui_spike::{parse_cli_args, WorkbenchApp};

fn main() -> eframe::Result<()> {
    let config = match parse_cli_args(std::env::args().skip(1)) {
        Ok(cfg) => cfg,
        Err(msg) => {
            eprintln!("error: {msg}");
            std::process::exit(2);
        }
    };

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_title("SciRes Workbench (egui spike)"),
        ..Default::default()
    };

    eframe::run_native(
        "SciRes Workbench (egui spike)",
        options,
        Box::new(move |_cc| Box::new(WorkbenchApp::with_config(config))),
    )
}
