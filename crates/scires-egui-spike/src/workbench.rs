//! Main egui workbench state, docked panel rendering, and non-blocking [`AppWorker`] wiring.

use crate::dock::{build_dock_state, DockTab};
use crate::plot::{render_plot, sample_plot_spec};
use crate::project::ProjectView;
use crate::theme::{color_to_egui, theme_to_visuals, ThemeMode};
use crate::worker::{AppWorker, WorkerCommand, WorkerEvent};
use crate::{KernelMode, WorkbenchConfig};
use eframe::egui::{self, Color32, Key, KeyboardShortcut, Modifiers, RichText, ScrollArea, TextEdit};
use egui_dock::{DockArea as EguiDockArea, DockState, Style, TabViewer};
use scires_app::App;
use scires_core::{Language, Value, Variable};
use scires_debug::DebugState;
use scires_julia_kernel::{JuliaKernelConfig, JuliaKernelFactory};
use scires_kernel::{
    mock::EchoKernelFactory, KernelHandshake, KernelStatus, Output, ValueProfile,
};
use scires_ui::{Layout, Palette, Theme};
use scires_viz::{PlotSpec, PLOT_MIME};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Category of an entry displayed in the console panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleKind {
    /// Standard output from kernel execution.
    Stdout,
    /// Standard error from kernel execution.
    Stderr,
    /// Rich MIME display output.
    Display,
    /// Structured error or command failure.
    Error,
    /// Informational lifecycle message (e.g. restart notice).
    Info,
}

/// Ordered console line produced by executing code or managing a kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleEntry {
    /// Entry classification.
    pub kind: ConsoleKind,
    /// Human-readable content.
    pub text: String,
}

impl ConsoleEntry {
    /// Create a new console entry.
    #[must_use]
    pub fn new(kind: ConsoleKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }

    /// Accessible text prefix so output streams never rely on colour alone.
    #[must_use]
    pub fn prefix(&self) -> &'static str {
        match self.kind {
            ConsoleKind::Stdout => "[out]",
            ConsoleKind::Stderr => "[stderr]",
            ConsoleKind::Display => "[display]",
            ConsoleKind::Error => "[error]",
            ConsoleKind::Info => "[info]",
        }
    }
}

/// State for the explicit cross-language `Send to...` transfer control.
#[derive(Debug, Clone)]
struct TransferDraft {
    source_language: Language,
    source_name: String,
    target_language: Language,
    target_name: String,
    status_message: Option<(bool, String)>,
}

impl Default for TransferDraft {
    fn default() -> Self {
        Self {
            source_language: Language::Julia,
            source_name: "x".into(),
            target_language: Language::Python,
            target_name: "x".into(),
            status_message: None,
        }
    }
}

/// Actions collected from docked panel widgets during a frame and applied after `DockArea::show`.
#[derive(Default)]
struct PanelActions {
    run_selection_or_buffer: bool,
    run_file: bool,
    save_file: bool,
    clear_console: bool,
    toggle_bp_line: Option<u32>,
    open_project_dir: Option<PathBuf>,
    open_script: Option<PathBuf>,
    trigger_transfer: bool,
}

/// Standalone or live-Julia native workbench wired to a non-blocking [`AppWorker`].
pub struct WorkbenchApp {
    worker: AppWorker,
    config: WorkbenchConfig,
    active_language: Language,
    kernel_statuses: HashMap<Language, KernelStatus>,
    handshakes: HashMap<Language, KernelHandshake>,
    variables: Vec<Variable>,
    layout: Layout,
    dock_state: DockState<DockTab>,
    theme_mode: ThemeMode,
    theme: Theme,
    project: ProjectView,
    project_path_input: String,
    project_error: Option<String>,
    demo_files: Vec<String>,
    active_file: PathBuf,
    editor_code: String,
    editor_selection: Option<String>,
    editor_dirty: bool,
    editor_status: Option<String>,
    console_entries: Vec<ConsoleEntry>,
    active_plot: PlotSpec,
    plot_error: Option<String>,
    transfer: TransferDraft,
    debug_state: DebugState,
    debug_notice: Option<String>,
    breakpoints: Vec<(PathBuf, u32)>,
}

impl Default for WorkbenchApp {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkbenchApp {
    /// Create a standalone workbench using `EchoKernel` for Julia and Python.
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(WorkbenchConfig::default())
    }

    /// Create a workbench configured for either standalone `EchoKernel` or live `JuliaKernel`.
    #[must_use]
    pub fn with_config(config: WorkbenchConfig) -> Self {
        let mut app = App::default();
        match &config.kernel_mode {
            KernelMode::Mock => {
                app.register_kernel(Arc::new(EchoKernelFactory::new(Language::Julia)));
            }
            KernelMode::LiveJulia { julia, project } => {
                app.register_kernel(Arc::new(JuliaKernelFactory::new(JuliaKernelConfig::new(
                    julia.clone(),
                    project.clone(),
                ))));
            }
        }
        app.register_kernel(Arc::new(EchoKernelFactory::new(Language::Python)));
        Self::with_app_and_config(app, config)
    }

    /// Create a workbench around a caller-supplied [`scires_app::App`] (useful for tests).
    #[must_use]
    pub fn with_app_and_config(app: App, config: WorkbenchConfig) -> Self {
        let worker = AppWorker::spawn(app);
        let layout = Layout::scientific();
        let dock_state = build_dock_state(&layout);
        let theme_mode = ThemeMode::Dark;
        let theme = theme_mode.theme();

        let (project, project_path_input, project_error) = match &config.project_dir {
            Some(dir) => match ProjectView::scan(dir) {
                Ok(view) => (view, dir.display().to_string(), None),
                Err(err) => (
                    ProjectView::default(),
                    dir.display().to_string(),
                    Some(err.to_string()),
                ),
            },
            None => (ProjectView::default(), String::new(), None),
        };

        let banner = match &config.kernel_mode {
            KernelMode::Mock => {
                "Standalone egui workbench ready (EchoKernel). Press Run or Ctrl+Enter to execute."
                    .to_owned()
            }
            KernelMode::LiveJulia { julia, project } => format!(
                "Live Julia mode configured (exe: {}, project: {}). No project code was executed on open.",
                julia.display(),
                project.display()
            ),
        };

        Self {
            worker,
            config,
            active_language: Language::Julia,
            kernel_statuses: HashMap::from([
                (Language::Julia, KernelStatus::NotStarted),
                (Language::Python, KernelStatus::NotStarted),
            ]),
            handshakes: HashMap::new(),
            variables: Vec::new(),
            layout,
            dock_state,
            theme_mode,
            theme,
            project,
            project_path_input,
            project_error,
            demo_files: vec![
                "analysis.jl".into(),
                "model.jl".into(),
                "Project.toml".into(),
                "preprocess.py".into(),
            ],
            active_file: PathBuf::from("analysis.jl"),
            editor_code: "x = 42\ny = 3.14".into(),
            editor_selection: None,
            editor_dirty: false,
            editor_status: None,
            console_entries: vec![ConsoleEntry::new(ConsoleKind::Info, banner)],
            active_plot: sample_plot_spec(),
            plot_error: None,
            transfer: TransferDraft::default(),
            debug_state: DebugState::Idle,
            debug_notice: None,
            breakpoints: Vec::new(),
        }
    }

    /// Borrow the active startup configuration.
    #[must_use]
    pub fn config(&self) -> &WorkbenchConfig {
        &self.config
    }

    /// Borrow the current [`scires_ui::Layout`].
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Borrow the current [`egui_dock::DockState`].
    #[must_use]
    pub fn dock_state(&self) -> &DockState<DockTab> {
        &self.dock_state
    }

    /// Borrow the current [`scires_ui::Theme`].
    #[must_use]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Current kernel lifecycle status for the active language.
    #[must_use]
    pub fn kernel_status(&self) -> KernelStatus {
        self.kernel_status_for(&self.active_language)
    }

    /// Current kernel lifecycle status for `language`.
    #[must_use]
    pub fn kernel_status_for(&self, language: &Language) -> KernelStatus {
        self.kernel_statuses
            .get(language)
            .copied()
            .unwrap_or(KernelStatus::NotStarted)
    }

    /// Cached variable summaries mirrored from the background worker.
    #[must_use]
    pub fn variables(&self) -> &[Variable] {
        &self.variables
    }

    /// Borrow the opened [`ProjectView`].
    #[must_use]
    pub fn project(&self) -> &ProjectView {
        &self.project
    }

    /// Borrow the current editor buffer.
    #[must_use]
    pub fn editor_code(&self) -> &str {
        &self.editor_code
    }

    /// Replace the editor buffer contents.
    pub fn set_editor_code(&mut self, code: impl Into<String>) {
        self.editor_code = code.into();
        self.editor_dirty = true;
    }

    /// Borrow ordered console entries.
    #[must_use]
    pub fn console_entries(&self) -> &[ConsoleEntry] {
        &self.console_entries
    }

    /// Borrow the active [`PlotSpec`].
    #[must_use]
    pub fn active_plot(&self) -> &PlotSpec {
        &self.active_plot
    }

    /// Borrow the latest plot parse/render error, if any.
    #[must_use]
    pub fn plot_error(&self) -> Option<&str> {
        self.plot_error.as_deref()
    }

    /// Borrow the latest explicit transfer feedback `(ok, message)`, if any.
    #[must_use]
    pub fn transfer_status(&self) -> Option<(bool, &str)> {
        self.transfer
            .status_message
            .as_ref()
            .map(|(ok, msg)| (*ok, msg.as_str()))
    }

    /// Borrow the debugger recovery notice shown after a kernel restart, if any.
    #[must_use]
    pub fn debug_notice(&self) -> Option<&str> {
        self.debug_notice.as_deref()
    }

    /// Toggle between Dark and Light themes using [`scires_ui::Theme`] tokens.
    pub fn toggle_theme(&mut self) {
        self.theme_mode.toggle();
        self.theme = self.theme_mode.theme();
    }

    /// Toggle visibility of a panel by id in [`scires_ui::Layout`] and rebuild the dock tree.
    pub fn toggle_panel(&mut self, id: &str) {
        if self.layout.toggle(id).is_ok() {
            self.dock_state = build_dock_state(&self.layout);
        }
    }

    /// Open a project directory read-only without running any code.
    pub fn open_project(&mut self, dir: &Path) {
        self.project_path_input = dir.display().to_string();
        match ProjectView::scan(dir) {
            Ok(view) => {
                self.project_error = None;
                self.project = view;
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Info,
                    format!(
                        "Opened project {} ({} .jl file(s); no code executed).",
                        dir.display(),
                        self.project.julia_files.len()
                    ),
                ));
            }
            Err(err) => {
                self.project_error = Some(err.to_string());
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Error,
                    format!("Could not open project {}: {err}", dir.display()),
                ));
            }
        }
    }

    /// Load a `.jl` script from the opened project into the editor.
    pub fn open_script(&mut self, rel_path: &Path) {
        match self.project.read_script(rel_path) {
            Ok(content) => {
                self.active_file = rel_path.to_path_buf();
                self.editor_code = content;
                self.editor_selection = None;
                self.editor_dirty = false;
                self.editor_status = Some(format!("Opened {}", rel_path.display()));
            }
            Err(err) => {
                self.editor_status = Some(format!("Open failed: {err}"));
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Error,
                    format!("Failed to open {}: {err}", rel_path.display()),
                ));
            }
        }
    }

    /// Save the current editor buffer to `active_file` inside the opened project.
    pub fn save_active_file(&mut self) {
        if self.project.root.is_none() {
            self.editor_status = Some("Open a project directory before saving.".into());
            return;
        }
        match self
            .project
            .save_script(&self.active_file, &self.editor_code)
        {
            Ok(()) => {
                self.editor_dirty = false;
                self.editor_status = Some(format!("Saved {}", self.active_file.display()));
            }
            Err(err) => {
                self.editor_status = Some(format!("Save failed: {err}"));
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Error,
                    format!("Failed to save {}: {err}", self.active_file.display()),
                ));
            }
        }
    }

    /// Enqueue execution of the current selection (when non-empty) or editor buffer on [`AppWorker`].
    pub fn execute_code(&mut self) {
        let code = self
            .editor_selection
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&self.editor_code)
            .to_owned();
        if let Err(err) = self.worker.send(WorkerCommand::Execute {
            language: self.active_language.clone(),
            code,
        }) {
            self.console_entries
                .push(ConsoleEntry::new(ConsoleKind::Error, err));
        }
    }

    /// Enqueue [`WorkerCommand::RunFile`] using the active file path and full editor buffer.
    pub fn run_active_file(&mut self) {
        if let Err(err) = self.worker.send(WorkerCommand::RunFile {
            path: self.active_file.clone(),
            code: self.editor_code.clone(),
        }) {
            self.console_entries
                .push(ConsoleEntry::new(ConsoleKind::Error, err));
        }
    }

    /// Fire an immediate out-of-band interrupt for the active kernel.
    pub fn interrupt_kernel(&mut self) {
        self.kernel_statuses
            .insert(self.active_language.clone(), KernelStatus::Interrupting);
        match self.worker.interrupt(&self.active_language) {
            Ok(()) => {
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Info,
                    format!("Interrupt sent to {} kernel.", self.active_language),
                ));
            }
            Err(err) => {
                self.console_entries
                    .push(ConsoleEntry::new(ConsoleKind::Error, err));
            }
        }
    }

    /// Enqueue [`WorkerCommand::Restart`] for the active kernel.
    pub fn restart_kernel(&mut self) {
        if let Err(err) = self
            .worker
            .send(WorkerCommand::Restart(self.active_language.clone()))
        {
            self.console_entries
                .push(ConsoleEntry::new(ConsoleKind::Error, err));
        }
    }

    /// Enqueue [`WorkerCommand::ToggleBreakpoint`] for `active_file` at `line`.
    pub fn toggle_breakpoint(&mut self, line: u32) {
        if let Err(err) = self.worker.send(WorkerCommand::ToggleBreakpoint {
            path: self.active_file.clone(),
            line,
        }) {
            self.console_entries
                .push(ConsoleEntry::new(ConsoleKind::Error, err));
        }
    }

    /// Enqueue an explicit cross-language value transfer (`scires.value` v1).
    pub fn transfer_value(
        &mut self,
        source: Language,
        source_name: impl Into<String>,
        target: Language,
        target_name: impl Into<String>,
    ) {
        let source_name = source_name.into();
        let target_name = target_name.into();
        self.transfer.source_language = source.clone();
        self.transfer.source_name = source_name.clone();
        self.transfer.target_language = target.clone();
        self.transfer.target_name = target_name.clone();
        self.transfer.status_message = Some((
            true,
            format!("Transferring {source}:{source_name} -> {target}:{target_name}..."),
        ));

        if let Err(err) = self.worker.send(WorkerCommand::TransferValue {
            source,
            source_name,
            target,
            target_name,
        }) {
            self.transfer.status_message = Some((false, err.clone()));
            self.console_entries
                .push(ConsoleEntry::new(ConsoleKind::Error, err));
        }
    }

    /// Drain all pending events from [`AppWorker`] and update UI state.
    pub fn poll_worker(&mut self) -> usize {
        let events = self.worker.drain_events();
        let count = events.len();
        for event in events {
            self.apply_worker_event(event);
        }
        count
    }

    /// Wait up to `timeout` for at least one worker event and drain any queued follow-ups (for tests).
    pub fn wait_and_poll(&mut self, timeout: std::time::Duration) -> usize {
        if let Some(first) = self.worker.recv_timeout(timeout) {
            self.apply_worker_event(first);
            1 + self.poll_worker()
        } else {
            0
        }
    }

    fn apply_worker_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::KernelStatusChanged { language, status } => {
                self.kernel_statuses.insert(language, status);
            }
            WorkerEvent::DebugStateChanged(state) => {
                self.debug_state = match state.as_str() {
                    "running" => DebugState::Running,
                    "terminated" => DebugState::Terminated,
                    _ => DebugState::Idle,
                };
            }
            WorkerEvent::HandshakeUpdated {
                language,
                handshake,
            } => {
                if let Some(hs) = handshake {
                    self.handshakes.insert(language, hs);
                } else {
                    self.handshakes.remove(&language);
                }
            }
            WorkerEvent::Executed { result, .. } => {
                for output in result.outputs {
                    match output {
                        Output::Stdout(text) => {
                            self.console_entries
                                .push(ConsoleEntry::new(ConsoleKind::Stdout, text));
                        }
                        Output::Stderr(text) => {
                            self.console_entries
                                .push(ConsoleEntry::new(ConsoleKind::Stderr, text));
                        }
                        Output::Display { mime, data } => {
                            if mime == PLOT_MIME {
                                match PlotSpec::from_json(&data) {
                                    Ok(spec) => {
                                        self.active_plot = spec;
                                        self.plot_error = None;
                                        self.console_entries.push(ConsoleEntry::new(
                                            ConsoleKind::Display,
                                            format!("Rendered {PLOT_MIME} in Plots panel."),
                                        ));
                                    }
                                    Err(err) => {
                                        let msg = format!(
                                            "Failed to parse {PLOT_MIME}: {err} (console output preserved)."
                                        );
                                        self.plot_error = Some(msg.clone());
                                        self.console_entries
                                            .push(ConsoleEntry::new(ConsoleKind::Error, msg));
                                    }
                                }
                            } else {
                                self.console_entries.push(ConsoleEntry::new(
                                    ConsoleKind::Display,
                                    format!("{mime}: {data}"),
                                ));
                            }
                        }
                    }
                }
            }
            WorkerEvent::VariablesUpdated(vars) => {
                self.variables = vars;
            }
            WorkerEvent::KernelRestarted { language } => {
                self.debug_state = DebugState::Idle;
                self.debug_notice = Some(format!(
                    "{language} kernel restarted — debug session reset; breakpoints remain stored."
                ));
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Info,
                    format!("Restarted {language} kernel (in-memory namespace cleared)."),
                ));
            }
            WorkerEvent::InterruptRequested { language } => {
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Info,
                    format!("Interrupt acknowledged for {language} kernel."),
                ));
            }
            WorkerEvent::BreakpointToggled {
                path,
                line,
                enabled,
            } => {
                if enabled {
                    if !self
                        .breakpoints
                        .iter()
                        .any(|(p, l)| p == &path && *l == line)
                    {
                        self.breakpoints.push((path, line));
                    }
                } else {
                    self.breakpoints
                        .retain(|(p, l)| !(p == &path && *l == line));
                }
            }
            WorkerEvent::ValueTransferred {
                source,
                source_name,
                target,
                target_name,
                bytes,
            } => {
                let msg = format!(
                    "Transferred {source}:{source_name} -> {target}:{target_name} ({bytes} bytes, scires.value v1)."
                );
                self.transfer.status_message = Some((true, msg.clone()));
                self.console_entries
                    .push(ConsoleEntry::new(ConsoleKind::Info, msg));
            }
            WorkerEvent::TransferFailed {
                source,
                target,
                message,
            } => {
                let msg = format!("Transfer {source} -> {target} failed: {message}");
                self.transfer.status_message = Some((false, msg.clone()));
                self.console_entries
                    .push(ConsoleEntry::new(ConsoleKind::Error, msg));
            }
            WorkerEvent::Error { context, message } => {
                self.console_entries.push(ConsoleEntry::new(
                    ConsoleKind::Error,
                    format!("{context}: {message}"),
                ));
            }
        }
    }

    fn environment_summary(&self) -> String {
        match &self.config.kernel_mode {
            KernelMode::Mock => match &self.project.root {
                Some(root) => format!("Env: Mock EchoKernel | Project: {}", root.display()),
                None => "Env: Standalone EchoKernel (no external Julia required)".into(),
            },
            KernelMode::LiveJulia { julia, project } => format!(
                "Env: Julia ({}) | Project: {}",
                julia.display(),
                project.display()
            ),
        }
    }

    /// Render one full workbench frame into `ctx` (also usable headlessly in tests).
    pub fn ui(&mut self, ctx: &egui::Context) {
        self.poll_worker();
        ctx.set_visuals(theme_to_visuals(&self.theme));

        if matches!(
            self.kernel_status(),
            KernelStatus::Starting
                | KernelStatus::Handshaking
                | KernelStatus::Busy
                | KernelStatus::Interrupting
                | KernelStatus::Restarting
        ) {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        let run_shortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Enter);
        if ctx.input_mut(|i| i.consume_shortcut(&run_shortcut)) {
            self.execute_code();
        }
        let save_shortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        if ctx.input_mut(|i| i.consume_shortcut(&save_shortcut)) {
            self.save_active_file();
        }

        let mut run_clicked = false;
        let mut interrupt_clicked = false;
        let mut restart_clicked = false;
        let mut theme_clicked = false;
        let mut panel_to_toggle: Option<String> = None;

        let active_status = self.kernel_status();

        egui::TopBottomPanel::top("scires_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("SciRes");
                ui.separator();

                let (icon, label, color) = kernel_status_badge(active_status, &self.theme.palette);
                ui.label(
                    RichText::new(format!("{icon} {}: {label}", self.active_language))
                        .color(color)
                        .strong(),
                );
                ui.separator();

                let run_enabled = !matches!(
                    active_status,
                    KernelStatus::Starting
                        | KernelStatus::Handshaking
                        | KernelStatus::Busy
                        | KernelStatus::Interrupting
                        | KernelStatus::Restarting
                );
                if ui
                    .add_enabled(run_enabled, egui::Button::new("▶ Run (Ctrl+Enter)"))
                    .clicked()
                {
                    run_clicked = true;
                }
                if ui.button("■ Interrupt").clicked() {
                    interrupt_clicked = true;
                }
                if ui.button("↻ Restart").clicked() {
                    restart_clicked = true;
                }
                ui.separator();

                ui.menu_button("Panels", |ui| {
                    for (id, label) in [
                        ("files", "Files"),
                        ("editor", "Editor"),
                        ("variables", "Variables"),
                        ("plots", "Plots"),
                        ("console", "Console"),
                        ("debugger", "Debugger"),
                    ] {
                        let visible = self.layout.panel(id).is_some_and(|p| p.visible);
                        let mark = if visible { "[x]" } else { "[ ]" };
                        if ui.button(format!("{mark} {label}")).clicked() {
                            panel_to_toggle = Some(id.to_owned());
                            ui.close_menu();
                        }
                    }
                });

                if ui
                    .button(format!("Theme: {}", self.theme_mode.label()))
                    .clicked()
                {
                    theme_clicked = true;
                }
            });
        });

        let env_summary = self.environment_summary();
        egui::TopBottomPanel::bottom("scires_status_strip").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let (k_icon, k_label, k_color) =
                    kernel_status_badge(active_status, &self.theme.palette);
                ui.label(
                    RichText::new(format!(
                        "{k_icon} Kernel ({}): {k_label}",
                        self.active_language
                    ))
                    .color(k_color),
                );
                ui.separator();
                ui.label(&env_summary);
                ui.separator();
                ui.label(format!(
                    "Debugger: {}",
                    debug_state_label(self.debug_state)
                ));
                ui.separator();
                ui.label(format!("Vars: {}", self.variables.len()));
            });
        });

        let mut dock_state = std::mem::replace(&mut self.dock_state, DockState::new(Vec::new()));
        let mut actions = PanelActions::default();

        {
            let mut viewer = WorkbenchTabViewer {
                palette: &self.theme.palette,
                project: &self.project,
                project_path_input: &mut self.project_path_input,
                project_error: self.project_error.as_deref(),
                demo_files: &self.demo_files,
                active_file: &mut self.active_file,
                editor_code: &mut self.editor_code,
                editor_selection: &mut self.editor_selection,
                editor_dirty: &mut self.editor_dirty,
                editor_status: self.editor_status.as_deref(),
                variables: &self.variables,
                handshakes: &self.handshakes,
                transfer: &mut self.transfer,
                console_entries: &self.console_entries,
                active_plot: &self.active_plot,
                plot_error: self.plot_error.as_deref(),
                debug_state: self.debug_state,
                debug_notice: self.debug_notice.as_deref(),
                breakpoints: &self.breakpoints,
                actions: &mut actions,
            };

            let style = Style::from_egui(ctx.style().as_ref());
            EguiDockArea::new(&mut dock_state)
                .style(style)
                .show(ctx, &mut viewer);
        }

        self.dock_state = dock_state;

        if let Some(dir) = actions.open_project_dir {
            self.open_project(&dir);
        }
        if let Some(rel) = actions.open_script {
            self.open_script(&rel);
        }
        if actions.save_file {
            self.save_active_file();
        }
        if actions.clear_console {
            self.console_entries.clear();
        }
        if let Some(line) = actions.toggle_bp_line {
            self.toggle_breakpoint(line);
        }
        if actions.trigger_transfer {
            let src = self.transfer.source_language.clone();
            let src_name = self.transfer.source_name.clone();
            let dst = self.transfer.target_language.clone();
            let dst_name = self.transfer.target_name.clone();
            self.transfer_value(src, src_name, dst, dst_name);
        }
        if actions.run_file {
            self.run_active_file();
        } else if run_clicked || actions.run_selection_or_buffer {
            self.execute_code();
        }
        if interrupt_clicked {
            self.interrupt_kernel();
        }
        if restart_clicked {
            self.restart_kernel();
        }
        if theme_clicked {
            self.toggle_theme();
        }
        if let Some(id) = panel_to_toggle {
            self.toggle_panel(&id);
        }
    }
}

impl eframe::App for WorkbenchApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

struct WorkbenchTabViewer<'a> {
    palette: &'a Palette,
    project: &'a ProjectView,
    project_path_input: &'a mut String,
    project_error: Option<&'a str>,
    demo_files: &'a [String],
    active_file: &'a mut PathBuf,
    editor_code: &'a mut String,
    editor_selection: &'a mut Option<String>,
    editor_dirty: &'a mut bool,
    editor_status: Option<&'a str>,
    variables: &'a [Variable],
    handshakes: &'a HashMap<Language, KernelHandshake>,
    transfer: &'a mut TransferDraft,
    console_entries: &'a [ConsoleEntry],
    active_plot: &'a PlotSpec,
    plot_error: Option<&'a str>,
    debug_state: DebugState,
    debug_notice: Option<&'a str>,
    breakpoints: &'a [(PathBuf, u32)],
    actions: &'a mut PanelActions,
}

impl TabViewer for WorkbenchTabViewer<'_> {
    type Tab = DockTab;

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        tab.title.clone().into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        match tab.id.as_str() {
            "files" => self.render_files(ui),
            "editor" => self.render_editor(ui),
            "variables" => self.render_variables(ui),
            "plots" => self.render_plots(ui),
            "console" => self.render_console(ui),
            "debugger" => self.render_debugger(ui),
            other => {
                ui.label(format!("Panel `{other}` has no registered view."));
            }
        }
    }
}

impl WorkbenchTabViewer<'_> {
    fn render_files(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Project & Files (read-only scan)").strong());
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(self.project_path_input)
                    .hint_text("Project directory...")
                    .desired_width(140.0),
            );
            if ui.button("Open").clicked() && !self.project_path_input.trim().is_empty() {
                self.actions.open_project_dir = Some(PathBuf::from(self.project_path_input.trim()));
            }
        });
        if let Some(err) = self.project_error {
            ui.colored_label(color_to_egui(self.palette.danger), format!("[error] {err}"));
        }
        ui.separator();

        if let Some(root) = &self.project.root {
            ui.small(format!("Root: {}", root.display()));
            ui.small(format!(
                "Project.toml: {} | Manifest.toml: {}",
                if self.project.has_project_toml {
                    "found"
                } else {
                    "absent"
                },
                if self.project.has_manifest_toml {
                    "found"
                } else {
                    "absent"
                }
            ));
            ui.separator();

            if self.project.julia_files.is_empty() {
                ui.label("No .jl files found in project.");
            } else {
                ScrollArea::vertical().show(ui, |ui| {
                    for file in &self.project.julia_files {
                        let selected = self.active_file == file;
                        if ui
                            .selectable_label(selected, file.display().to_string())
                            .clicked()
                        {
                            self.actions.open_script = Some(file.clone());
                        }
                    }
                });
            }
        } else {
            ui.small("No project opened (showing scratch files).");
            for file in self.demo_files {
                let selected = self.active_file.to_string_lossy() == file.as_str();
                if ui.selectable_label(selected, file).clicked() {
                    *self.active_file = PathBuf::from(file);
                }
            }
        }
    }

    fn render_editor(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let dirty_mark = if *self.editor_dirty { "*" } else { "" };
            ui.strong(format!("File: {}{dirty_mark}", self.active_file.display()));
            if ui.button("Save (Ctrl+S)").clicked() {
                self.actions.save_file = true;
            }
            if ui.button("▶ Run File").clicked() {
                self.actions.run_file = true;
            }
            if ui.button("▶ Run Selection / Buffer (Ctrl+Enter)").clicked() {
                self.actions.run_selection_or_buffer = true;
            }
        });
        if let Some(status) = self.editor_status {
            ui.small(status);
        }
        ui.separator();

        let line_count = self.editor_code.lines().count().max(1);
        let gutter: String = (1..=line_count)
            .map(|n| format!("{n:>3}"))
            .collect::<Vec<_>>()
            .join("\n");

        ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.label(
                    RichText::new(gutter)
                        .monospace()
                        .color(color_to_egui(self.palette.text_muted)),
                );
                let output = TextEdit::multiline(self.editor_code)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(12)
                    .show(ui);
                if output.response.changed() {
                    *self.editor_dirty = true;
                }
                *self.editor_selection = output.cursor_range.and_then(|range| {
                    let [a, b] = range.sorted_cursors();
                    if a.ccursor.index == b.ccursor.index {
                        None
                    } else {
                        Some(
                            self.editor_code
                                .chars()
                                .skip(a.ccursor.index)
                                .take(b.ccursor.index.saturating_sub(a.ccursor.index))
                                .collect(),
                        )
                    }
                });
            });
        });
    }

    fn render_variables(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Workspace Variables (grouped by language)").strong());
        ui.separator();

        if self.variables.is_empty() {
            ui.label("No variables yet. Run e.g. `x = 42` in the editor.");
        } else {
            let mut grouped: BTreeMap<Language, Vec<&Variable>> = BTreeMap::new();
            for var in self.variables {
                grouped.entry(var.language.clone()).or_default().push(var);
            }

            ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    for (lang, vars) in grouped {
                        ui.strong(format!("{lang} ({})", vars.len()));
                        egui::Grid::new(format!("scires_variables_grid_{lang}"))
                            .striped(true)
                            .show(ui, |ui| {
                                ui.strong("Name");
                                ui.strong("Type");
                                ui.strong("Size");
                                ui.strong("Preview");
                                ui.strong("Action");
                                ui.end_row();

                                for var in vars {
                                    let size = var
                                        .value
                                        .size()
                                        .iter()
                                        .map(usize::to_string)
                                        .collect::<Vec<_>>()
                                        .join("x");
                                    ui.monospace(&var.name);
                                    ui.label(var.value.type_label());
                                    ui.monospace(size);
                                    ui.monospace(value_preview(&var.value));
                                    if ui.small_button("Send...").clicked() {
                                        self.transfer.source_language = var.language.clone();
                                        self.transfer.source_name = var.name.clone();
                                        self.transfer.target_name = var.name.clone();
                                        self.transfer.target_language =
                                            if var.language == Language::Julia {
                                                Language::Python
                                            } else {
                                                Language::Julia
                                            };
                                    }
                                    ui.end_row();
                                }
                            });
                        ui.add_space(4.0);
                    }
                });
        }

        ui.separator();
        ui.label(RichText::new("Explicit Transfer (Send to...)").strong());
        let profile = ValueProfile::scires_v1();
        let src_profile = profile_support_label(
            self.handshakes.get(&self.transfer.source_language),
            &profile,
        );
        let dst_profile = profile_support_label(
            self.handshakes.get(&self.transfer.target_language),
            &profile,
        );
        ui.small(format!(
            "scires.value v1 — {}: {src_profile} | {}: {dst_profile}",
            self.transfer.source_language, self.transfer.target_language
        ));

        ui.horizontal_wrapped(|ui| {
            ui.label("From:");
            egui::ComboBox::from_id_source("transfer_src_lang")
                .selected_text(self.transfer.source_language.to_string())
                .show_ui(ui, |ui| {
                    for lang in [Language::Julia, Language::Python, Language::R] {
                        let label = lang.to_string();
                        ui.selectable_value(&mut self.transfer.source_language, lang, label);
                    }
                });
            ui.add(
                TextEdit::singleline(&mut self.transfer.source_name)
                    .hint_text("source var")
                    .desired_width(72.0),
            );
            ui.label("-> To:");
            egui::ComboBox::from_id_source("transfer_dst_lang")
                .selected_text(self.transfer.target_language.to_string())
                .show_ui(ui, |ui| {
                    for lang in [Language::Python, Language::Julia, Language::R] {
                        let label = lang.to_string();
                        ui.selectable_value(&mut self.transfer.target_language, lang, label);
                    }
                });
            ui.add(
                TextEdit::singleline(&mut self.transfer.target_name)
                    .hint_text("dest var")
                    .desired_width(72.0),
            );
            if ui.button("Transfer").clicked() {
                self.actions.trigger_transfer = true;
            }
        });

        if let Some((ok, msg)) = &self.transfer.status_message {
            let color = if *ok {
                color_to_egui(self.palette.success)
            } else {
                color_to_egui(self.palette.danger)
            };
            let prefix = if *ok { "[ok]" } else { "[error]" };
            ui.colored_label(color, format!("{prefix} {msg}"));
        }
    }

    fn render_plots(&self, ui: &mut egui::Ui) {
        if let Some(err) = self.plot_error {
            ui.colored_label(
                color_to_egui(self.palette.danger),
                format!("[error] {err}"),
            );
            ui.separator();
        }
        if let Err(err) = render_plot(ui, self.active_plot, self.palette) {
            ui.colored_label(
                color_to_egui(self.palette.danger),
                format!("[error] Plot render failed: {err}"),
            );
        }
    }

    fn render_console(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Console Output");
            if ui.button("Clear").clicked() {
                self.actions.clear_console = true;
            }
        });
        ui.separator();
        ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for entry in self.console_entries {
                    let color = match entry.kind {
                        ConsoleKind::Stdout => color_to_egui(self.palette.text),
                        ConsoleKind::Stderr | ConsoleKind::Error => {
                            color_to_egui(self.palette.danger)
                        }
                        ConsoleKind::Display => color_to_egui(self.palette.accent),
                        ConsoleKind::Info => color_to_egui(self.palette.text_muted),
                    };
                    ui.label(
                        RichText::new(format!("{} {}", entry.prefix(), entry.text))
                            .monospace()
                            .color(color),
                    );
                }
            });
    }

    fn render_debugger(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong(format!("Session: {}", debug_state_label(self.debug_state)));
            if ui.button("Toggle BP line 1").clicked() {
                self.actions.toggle_bp_line = Some(1);
            }
        });
        if let Some(notice) = self.debug_notice {
            ui.colored_label(
                color_to_egui(self.palette.warning),
                format!("[warn] {notice}"),
            );
        }
        ui.separator();
        ui.small("DAP adapter not attached in standalone spike; displaying BreakpointStore & DebugState.");
        if self.breakpoints.is_empty() {
            ui.label("Breakpoints: none");
        } else {
            for (file, line) in self.breakpoints {
                ui.monospace(format!("● {}:{line}", file.display()));
            }
        }
    }
}

fn profile_support_label(handshake: Option<&KernelHandshake>, profile: &ValueProfile) -> &'static str {
    match handshake {
        None => "not started",
        Some(hs) if hs.value_profiles.contains(profile) => "supported",
        Some(_) => "unsupported",
    }
}

fn kernel_status_badge(
    status: KernelStatus,
    palette: &Palette,
) -> (&'static str, &'static str, Color32) {
    match status {
        KernelStatus::NotStarted => ("○", "Not started", color_to_egui(palette.text_muted)),
        KernelStatus::Starting => ("◐", "Starting", color_to_egui(palette.warning)),
        KernelStatus::Handshaking => ("◑", "Handshaking", color_to_egui(palette.warning)),
        KernelStatus::Idle => ("●", "Ready", color_to_egui(palette.success)),
        KernelStatus::Busy => ("◉", "Running", color_to_egui(palette.warning)),
        KernelStatus::Interrupting => ("◆", "Interrupting", color_to_egui(palette.warning)),
        KernelStatus::Restarting => ("↻", "Restarting", color_to_egui(palette.warning)),
        KernelStatus::Failed => ("▲", "Failed", color_to_egui(palette.danger)),
        KernelStatus::Stopped => ("■", "Stopped", color_to_egui(palette.text_muted)),
    }
}

fn debug_state_label(state: DebugState) -> &'static str {
    match state {
        DebugState::Idle => "○ Idle",
        DebugState::Running => "◉ Running",
        DebugState::Paused(_) => "⏸ Paused",
        DebugState::Terminated => "■ Terminated",
    }
}

fn value_preview(value: &Value) -> String {
    match value {
        Value::Nil => "nothing".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => format!("{f:.4}"),
        Value::Complex { re, im } => format!("{re} + {im}im"),
        Value::Str(s) => format!("\"{s}\""),
        Value::Array { preview, .. } => format!("[{}]", preview.join(", ")),
        Value::Table { columns, rows } => format!("{rows}x{} table", columns.len()),
        Value::Opaque { summary, .. } => summary.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scires_kernel::{
        ExecuteRequest, ExecuteResult, Kernel, KernelCapabilities, KernelError, KernelFactory,
        KernelInfo,
    };
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn drain_until(wb: &mut WorkbenchApp, pred: impl Fn(&WorkbenchApp) -> bool) {
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while !pred(wb) && std::time::Instant::now() < deadline {
            wb.wait_and_poll(Duration::from_millis(50));
        }
    }

    #[test]
    fn headless_workbench_renders_and_executes_code_via_worker() {
        let mut wb = WorkbenchApp::new();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();

        let initial_out = ctx.run(egui::RawInput::default(), |ctx| {
            wb.ui(ctx);
        });
        assert!(!initial_out.shapes.is_empty());
        assert!(
            initial_out.platform_output.accesskit_update.is_some(),
            "AccessKit tree update should be emitted when enabled"
        );
        assert_eq!(wb.kernel_status(), KernelStatus::NotStarted);

        wb.set_editor_code("alpha = 7");
        wb.execute_code();
        drain_until(&mut wb, |w| {
            w.variables()
                .iter()
                .any(|v| v.name == "alpha" && v.value == Value::Int(7))
        });

        assert_eq!(wb.kernel_status(), KernelStatus::Idle);
        assert!(wb
            .console_entries()
            .iter()
            .any(|e| e.kind == ConsoleKind::Stdout && e.text.contains("alpha = 7")));

        wb.toggle_theme();
        let second_out = ctx.run(egui::RawInput::default(), |ctx| {
            wb.ui(ctx);
        });
        assert!(!second_out.shapes.is_empty());
        assert_eq!(wb.theme().name, "SciRes Light");
    }

    #[test]
    fn restart_clears_workspace_and_sets_debugger_recovery_notice() {
        let mut wb = WorkbenchApp::new();
        wb.set_editor_code("x = 10");
        wb.execute_code();
        drain_until(&mut wb, |w| !w.variables().is_empty());

        wb.restart_kernel();
        drain_until(&mut wb, |w| w.debug_notice().is_some());

        assert!(wb.variables().is_empty());
        assert!(wb
            .debug_notice()
            .is_some_and(|n| n.contains("restarted")));
    }

    #[test]
    fn toggle_breakpoint_tracks_active_file() {
        let mut wb = WorkbenchApp::new();
        wb.toggle_breakpoint(5);
        drain_until(&mut wb, |w| !w.breakpoints.is_empty());
        assert_eq!(wb.breakpoints, vec![(PathBuf::from("analysis.jl"), 5)]);

        wb.toggle_breakpoint(5);
        drain_until(&mut wb, |w| w.breakpoints.is_empty());
        assert!(wb.breakpoints.is_empty());
    }

    #[test]
    fn plot_mime_routing_handles_valid_and_malformed_payloads() {
        struct PlotKernel(KernelStatus);
        impl Kernel for PlotKernel {
            fn info(&self) -> KernelInfo {
                KernelInfo {
                    language: Language::Julia,
                    implementation: "plot-mock".into(),
                    language_version: "1.0".into(),
                }
            }
            fn status(&self) -> KernelStatus {
                self.0
            }
            fn start(&mut self) -> Result<(), KernelError> {
                self.0 = KernelStatus::Idle;
                Ok(())
            }
            fn execute(&mut self, req: &ExecuteRequest) -> Result<ExecuteResult, KernelError> {
                let outputs = if req.code == "valid" {
                    let spec = PlotSpec::plot(vec![0.0, 1.0, 2.0], vec![0.0, 2.0, 4.0])
                        .title("Linear Fit")
                        .labels("x", "2x")
                        .label("line");
                    vec![
                        Output::Stdout("plot ok".into()),
                        Output::Display {
                            mime: PLOT_MIME.into(),
                            data: spec.to_json().unwrap(),
                        },
                    ]
                } else {
                    vec![
                        Output::Stdout("preserved stdout".into()),
                        Output::Display {
                            mime: PLOT_MIME.into(),
                            data: "{not valid plot json".into(),
                        },
                    ]
                };
                Ok(ExecuteResult {
                    request_id: req.request_id.clone(),
                    execution_count: 1,
                    outputs,
                })
            }
            fn interrupt(&mut self) -> Result<(), KernelError> {
                Ok(())
            }
            fn variables(&mut self) -> Result<Vec<Variable>, KernelError> {
                Ok(Vec::new())
            }
            fn shutdown(&mut self) -> Result<(), KernelError> {
                self.0 = KernelStatus::Stopped;
                Ok(())
            }
            fn handshake(&self) -> KernelHandshake {
                KernelHandshake::new(self.info(), KernelCapabilities::default())
            }
        }
        struct PlotFactory;
        impl KernelFactory for PlotFactory {
            fn language(&self) -> Language {
                Language::Julia
            }
            fn create(&self) -> Result<Box<dyn Kernel>, KernelError> {
                Ok(Box::new(PlotKernel(KernelStatus::NotStarted)))
            }
        }

        let mut app = App::default();
        app.register_kernel(Arc::new(PlotFactory));
        let mut wb = WorkbenchApp::with_app_and_config(app, WorkbenchConfig::default());

        wb.set_editor_code("valid");
        wb.execute_code();
        drain_until(&mut wb, |w| {
            w.active_plot().title.as_deref() == Some("Linear Fit")
        });
        assert!(wb.plot_error().is_none());

        wb.set_editor_code("bad");
        wb.execute_code();
        drain_until(&mut wb, |w| w.plot_error().is_some());
        assert!(wb
            .console_entries()
            .iter()
            .any(|e| e.kind == ConsoleKind::Stdout && e.text.contains("preserved stdout")));
    }

    #[test]
    fn explicit_transfer_reports_success_and_unsupported_error() {
        struct TransferKernel {
            lang: Language,
            status: KernelStatus,
            supports_profile: bool,
            store: HashMap<String, Vec<u8>>,
        }
        impl Kernel for TransferKernel {
            fn info(&self) -> KernelInfo {
                KernelInfo {
                    language: self.lang.clone(),
                    implementation: "transfer-mock".into(),
                    language_version: "1.0".into(),
                }
            }
            fn status(&self) -> KernelStatus {
                self.status
            }
            fn start(&mut self) -> Result<(), KernelError> {
                self.status = KernelStatus::Idle;
                Ok(())
            }
            fn execute(&mut self, req: &ExecuteRequest) -> Result<ExecuteResult, KernelError> {
                Ok(ExecuteResult {
                    request_id: req.request_id.clone(),
                    execution_count: 1,
                    outputs: vec![],
                })
            }
            fn interrupt(&mut self) -> Result<(), KernelError> {
                Ok(())
            }
            fn variables(&mut self) -> Result<Vec<Variable>, KernelError> {
                Ok(Vec::new())
            }
            fn shutdown(&mut self) -> Result<(), KernelError> {
                self.status = KernelStatus::Stopped;
                Ok(())
            }
            fn handshake(&self) -> KernelHandshake {
                let hs = KernelHandshake::new(self.info(), KernelCapabilities::default());
                if self.supports_profile {
                    hs.with_value_profiles(vec![ValueProfile::scires_v1()])
                } else {
                    hs
                }
            }
            fn export_value(
                &mut self,
                name: &str,
                profile: &ValueProfile,
            ) -> Result<Vec<u8>, KernelError> {
                if !self.supports_profile {
                    return Err(KernelError::UnsupportedValueProfile {
                        id: profile.id.clone(),
                        version: profile.version,
                    });
                }
                self.store
                    .get(name)
                    .cloned()
                    .ok_or_else(|| KernelError::Transfer(format!("missing `{name}`")))
            }
            fn import_value(
                &mut self,
                name: &str,
                profile: &ValueProfile,
                payload: &[u8],
            ) -> Result<(), KernelError> {
                if !self.supports_profile {
                    return Err(KernelError::UnsupportedValueProfile {
                        id: profile.id.clone(),
                        version: profile.version,
                    });
                }
                self.store.insert(name.to_owned(), payload.to_vec());
                Ok(())
            }
        }
        struct TransferFactory {
            lang: Language,
            supports_profile: bool,
            seed: Option<(&'static str, &'static [u8])>,
        }
        impl KernelFactory for TransferFactory {
            fn language(&self) -> Language {
                self.lang.clone()
            }
            fn create(&self) -> Result<Box<dyn Kernel>, KernelError> {
                let mut store = HashMap::new();
                if let Some((k, v)) = self.seed {
                    store.insert(k.to_owned(), v.to_vec());
                }
                Ok(Box::new(TransferKernel {
                    lang: self.lang.clone(),
                    status: KernelStatus::NotStarted,
                    supports_profile: self.supports_profile,
                    store,
                }))
            }
        }

        let mut app = App::default();
        app.register_kernel(Arc::new(TransferFactory {
            lang: Language::Julia,
            supports_profile: true,
            seed: Some(("vec_a", b"arrow-v1-bytes")),
        }));
        app.register_kernel(Arc::new(TransferFactory {
            lang: Language::Python,
            supports_profile: true,
            seed: None,
        }));
        app.register_kernel(Arc::new(TransferFactory {
            lang: Language::R,
            supports_profile: false,
            seed: None,
        }));

        let mut wb = WorkbenchApp::with_app_and_config(app, WorkbenchConfig::default());

        wb.transfer_value(Language::Julia, "vec_a", Language::Python, "vec_b");
        drain_until(&mut wb, |w| {
            w.transfer_status()
                .is_some_and(|(ok, msg)| ok && msg.contains("14 bytes"))
        });

        wb.transfer_value(Language::Julia, "vec_a", Language::R, "vec_r");
        drain_until(&mut wb, |w| {
            w.transfer_status()
                .is_some_and(|(ok, msg)| !ok && msg.contains("unsupported value profile"))
        });
    }

    #[test]
    fn open_project_and_save_script_from_workbench() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scires_egui_wb_proj_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Project.toml"), "name = \"Spike\"\n").unwrap();
        std::fs::write(dir.join("script.jl"), "z = 1\n").unwrap();

        let mut wb = WorkbenchApp::new();
        wb.open_project(&dir);
        assert!(wb.project().has_project_toml);
        assert_eq!(wb.kernel_status(), KernelStatus::NotStarted);

        wb.open_script(Path::new("script.jl"));
        assert_eq!(wb.editor_code(), "z = 1\n");

        wb.set_editor_code("z = 123\n");
        wb.save_active_file();
        assert_eq!(
            std::fs::read_to_string(dir.join("script.jl")).unwrap(),
            "z = 123\n"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
