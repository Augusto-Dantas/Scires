//! Bounded native UI workbench spike built on `eframe` / `egui`, `egui_dock`, and `egui_plot`.
//!
//! This crate validates [`scires_ui`] (`Layout`, `Theme`), [`scires_viz`] (`PlotSpec`),
//! [`scires_julia_kernel`] (`JuliaKernelFactory`), and [`scires_app`] (`App`, `Command`, `Reply`)
//! against the desktop workbench requirements in `docs/UI_UX.md` while keeping every domain crate
//! toolkit-agnostic and `unsafe`-free.
//!
//! # Examples
//!
//! ```
//! use scires_egui_spike::{build_dock_state, dock_tab_ids, theme_to_visuals};
//! use scires_ui::{Layout, Theme};
//!
//! let visuals = theme_to_visuals(&Theme::dark());
//! assert!(visuals.dark_mode);
//!
//! let dock = build_dock_state(&Layout::scientific());
//! let ids = dock_tab_ids(&dock);
//! assert_eq!(ids.len(), 6);
//! assert!(ids.contains(&"editor".to_string()));
//! assert!(ids.contains(&"console".to_string()));
//! ```

mod dock;
mod plot;
mod project;
mod theme;
mod workbench;
mod worker;

use scires_julia_kernel::discover_julia;
use std::path::PathBuf;

pub use dock::{build_dock_state, dock_tab_ids, DockTab};
pub use plot::{plot_accessibility_summary, render_plot, sample_plot_spec};
pub use project::ProjectView;
pub use theme::{color_to_egui, theme_to_visuals, ThemeMode};
pub use workbench::{ConsoleEntry, ConsoleKind, WorkbenchApp};
pub use worker::{parse_kernel_status, AppWorker, WorkerCommand, WorkerEvent};

/// Runtime kernel backend selection for [`WorkbenchApp`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum KernelMode {
    /// Standalone in-process mock mode (`EchoKernel`) requiring no external Julia installation.
    #[default]
    Mock,
    /// Out-of-process live Julia kernel via [`scires_julia_kernel::JuliaKernelFactory`].
    LiveJulia {
        /// Path to the `julia` executable.
        julia: PathBuf,
        /// Path to the Julia project environment (`--project=...`).
        project: PathBuf,
    },
}

/// Startup configuration parsed from CLI flags and environment variables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbenchConfig {
    /// Kernel backend mode (default: [`KernelMode::Mock`]).
    pub kernel_mode: KernelMode,
    /// Optional project directory to scan read-only in the `Files` panel.
    pub project_dir: Option<PathBuf>,
}

/// Parse CLI arguments (`--julia`, `--julia-exe <path>`, `--project <dir>`) and fall back to
/// `SCIRES_JULIA_PROJECT` when `--julia` is requested without an explicit `--project`.
///
/// # Errors
///
/// Returns a usage diagnostic if a flag expects a value that was omitted or an unknown flag is passed.
pub fn parse_cli_args<I, S>(args: I) -> Result<WorkbenchConfig, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut use_julia = false;
    let mut julia_exe: Option<PathBuf> = None;
    let mut project_dir: Option<PathBuf> = None;

    let mut iter = args.into_iter().map(Into::into);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--julia" => {
                use_julia = true;
            }
            "--julia-exe" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "missing value after `--julia-exe`".to_owned())?;
                use_julia = true;
                julia_exe = Some(PathBuf::from(value));
            }
            "--project" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "missing value after `--project`".to_owned())?;
                project_dir = Some(PathBuf::from(value));
            }
            other => {
                return Err(format!(
                    "unrecognized argument `{other}` (supported: --julia, --julia-exe <path>, --project <dir>)"
                ));
            }
        }
    }

    let env_project = std::env::var_os("SCIRES_JULIA_PROJECT").map(PathBuf::from);
    let effective_project = project_dir.clone().or(env_project);

    let kernel_mode = if use_julia {
        let julia = julia_exe
            .or_else(discover_julia)
            .unwrap_or_else(|| PathBuf::from("julia"));
        let project = effective_project
            .clone()
            .unwrap_or_else(|| PathBuf::from("."));
        KernelMode::LiveJulia { julia, project }
    } else {
        KernelMode::Mock
    };

    let project_dir = project_dir.or_else(|| match &kernel_mode {
        KernelMode::LiveJulia { project, .. } => Some(project.clone()),
        KernelMode::Mock => None,
    });

    Ok(WorkbenchConfig {
        kernel_mode,
        project_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_mock_and_live_julia_cli_args() {
        let default_cfg = parse_cli_args(std::iter::empty::<&str>()).unwrap();
        assert_eq!(default_cfg.kernel_mode, KernelMode::Mock);

        let live_cfg = parse_cli_args([
            "--julia",
            "--julia-exe",
            "/opt/julia/bin/julia",
            "--project",
            "/tmp/demo-proj",
        ])
        .unwrap();
        assert_eq!(
            live_cfg.kernel_mode,
            KernelMode::LiveJulia {
                julia: PathBuf::from("/opt/julia/bin/julia"),
                project: PathBuf::from("/tmp/demo-proj"),
            }
        );
        assert_eq!(live_cfg.project_dir, Some(PathBuf::from("/tmp/demo-proj")));

        assert!(parse_cli_args(["--project"]).is_err());
        assert!(parse_cli_args(["--unknown"]).is_err());
    }
}
