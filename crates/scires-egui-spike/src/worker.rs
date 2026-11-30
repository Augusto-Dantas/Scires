//! Non-blocking background worker owning [`scires_app::App`] off the UI thread.
//!
//! Commands are sent over `std::sync::mpsc` so code execution never blocks the egui frame loop,
//! while a shared [`KernelControl`] registry allows out-of-band interrupts to fire immediately
//! even while a kernel execution is in flight.

use scires_app::{App, Command, Reply};
use scires_core::{DomainEvent, Language, Variable};
use scires_kernel::{ExecuteResult, KernelControl, KernelHandshake, KernelStatus};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

/// Commands sent from the UI thread to the background [`AppWorker`].
#[derive(Debug, Clone)]
pub enum WorkerCommand {
    /// Execute source code in `language`.
    Execute {
        /// Target kernel language.
        language: Language,
        /// Source code to run.
        code: String,
    },
    /// Execute a file, inferring language from its path extension.
    RunFile {
        /// File path (used for language detection).
        path: PathBuf,
        /// File contents to execute.
        code: String,
    },
    /// Interrupt a kernel via the command queue (used if no out-of-band handle is cached yet).
    Interrupt(Language),
    /// Restart a kernel and clear its in-memory namespace.
    Restart(Language),
    /// Toggle a breakpoint in `scires_debug::BreakpointStore`.
    ToggleBreakpoint {
        /// Source file path.
        path: PathBuf,
        /// 1-based line number.
        line: u32,
    },
    /// Query the validated [`KernelHandshake`] for a kernel.
    QueryHandshake(Language),
    /// Explicitly transfer a named variable using the negotiated `scires.value` v1 profile.
    TransferValue {
        /// Source kernel language.
        source: Language,
        /// Source variable name.
        source_name: String,
        /// Target kernel language.
        target: Language,
        /// Destination variable name.
        target_name: String,
    },
    /// Shut down kernels gracefully and terminate the worker thread.
    Shutdown,
}

/// Asynchronous events streamed from [`AppWorker`] back to the UI thread.
#[derive(Debug, Clone)]
pub enum WorkerEvent {
    /// Kernel lifecycle status changed (aligned with `docs/UI_UX.md` §6).
    KernelStatusChanged {
        /// Kernel language.
        language: Language,
        /// New lifecycle status.
        status: KernelStatus,
    },
    /// Debugger state changed.
    DebugStateChanged(String),
    /// Validated handshake snapshot for a kernel.
    HandshakeUpdated {
        /// Kernel language.
        language: Language,
        /// Validated handshake if the kernel is running.
        handshake: Option<KernelHandshake>,
    },
    /// Execution finished with ordered outputs.
    Executed {
        /// Kernel language that ran the request.
        language: Language,
        /// Execution result containing stdout, stderr, and MIME display outputs.
        result: ExecuteResult,
    },
    /// Refreshed workspace variable summaries across all kernels.
    VariablesUpdated(Vec<Variable>),
    /// Kernel was restarted and its namespace cleared.
    KernelRestarted {
        /// Restarted kernel language.
        language: Language,
    },
    /// Out-of-band or queued interrupt was delivered.
    InterruptRequested {
        /// Interrupted kernel language.
        language: Language,
    },
    /// Breakpoint state toggled.
    BreakpointToggled {
        /// Source file path.
        path: PathBuf,
        /// 1-based line number.
        line: u32,
        /// `true` if enabled, `false` if removed.
        enabled: bool,
    },
    /// Explicit cross-language transfer succeeded.
    ValueTransferred {
        /// Source kernel language.
        source: Language,
        /// Source variable name.
        source_name: String,
        /// Target kernel language.
        target: Language,
        /// Destination variable name.
        target_name: String,
        /// Encoded Arrow IPC payload size in bytes.
        bytes: usize,
    },
    /// Explicit cross-language transfer failed (unsupported profile, missing variable, etc.).
    TransferFailed {
        /// Source kernel language.
        source: Language,
        /// Target kernel language.
        target: Language,
        /// Diagnostic error message.
        message: String,
    },
    /// General command or kernel error.
    Error {
        /// Short operation context (e.g. `"execute"`, `"restart"`).
        context: String,
        /// Human-readable diagnostic.
        message: String,
    },
}

/// Handle to the dedicated background thread running [`scires_app::App`].
pub struct AppWorker {
    tx: Sender<WorkerCommand>,
    rx: Receiver<WorkerEvent>,
    controls: Arc<Mutex<HashMap<Language, Arc<dyn KernelControl>>>>,
    handle: Option<JoinHandle<()>>,
}

impl AppWorker {
    /// Spawn a background worker owning `app`.
    #[must_use]
    pub fn spawn(app: App) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();
        let controls: Arc<Mutex<HashMap<Language, Arc<dyn KernelControl>>>> =
            Arc::new(Mutex::new(HashMap::new()));

        let sub_tx = evt_tx.clone();
        app.events().subscribe(Box::new(move |event| match event {
            DomainEvent::KernelStatus { language, status } => {
                let _ = sub_tx.send(WorkerEvent::KernelStatusChanged {
                    language: language.clone(),
                    status: parse_kernel_status(status),
                });
            }
            DomainEvent::DebugState(state) => {
                let _ = sub_tx.send(WorkerEvent::DebugStateChanged(state.clone()));
            }
            _ => {}
        }));

        let worker_controls = Arc::clone(&controls);
        let handle = thread::Builder::new()
            .name("scires-app-worker".into())
            .spawn(move || run_worker_loop(app, cmd_rx, evt_tx, worker_controls))
            .expect("spawn scires-app-worker thread");

        Self {
            tx: cmd_tx,
            rx: evt_rx,
            controls,
            handle: Some(handle),
        }
    }

    /// Enqueue a command on the background worker without blocking.
    ///
    /// # Errors
    ///
    /// Returns an error string if the worker thread has already exited.
    pub fn send(&self, cmd: WorkerCommand) -> Result<(), String> {
        self.tx
            .send(cmd)
            .map_err(|err| format!("worker channel closed: {err}"))
    }

    /// Fire an immediate out-of-band interrupt via [`KernelControl`] when available,
    /// falling back to the worker command queue otherwise.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic message if out-of-band interruption fails or the worker is closed.
    pub fn interrupt(&self, language: &Language) -> Result<(), String> {
        let cached = self
            .controls
            .lock()
            .ok()
            .and_then(|map| map.get(language).cloned());
        if let Some(ctrl) = cached {
            return ctrl
                .interrupt()
                .map_err(|err| format!("out-of-band interrupt failed ({language}): {err}"));
        }
        self.send(WorkerCommand::Interrupt(language.clone()))
    }

    /// Drain all pending [`WorkerEvent`]s without blocking the UI thread.
    pub fn drain_events(&self) -> Vec<WorkerEvent> {
        let mut out = Vec::new();
        while let Ok(evt) = self.rx.try_recv() {
            out.push(evt);
        }
        out
    }

    /// Wait for the next [`WorkerEvent`] up to `timeout` (primarily for headless tests).
    pub fn recv_timeout(&self, timeout: std::time::Duration) -> Option<WorkerEvent> {
        self.rx.recv_timeout(timeout).ok()
    }
}

impl Drop for AppWorker {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerCommand::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn run_worker_loop(
    mut app: App,
    cmd_rx: Receiver<WorkerCommand>,
    evt_tx: Sender<WorkerEvent>,
    controls: Arc<Mutex<HashMap<Language, Arc<dyn KernelControl>>>>,
) {
    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            WorkerCommand::Execute { language, code } => {
                let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                    language: language.clone(),
                    status: KernelStatus::Busy,
                });
                match app.dispatch(Command::Execute {
                    language: language.clone(),
                    code,
                }) {
                    Ok(Reply::Executed(result)) => {
                        refresh_control_and_handshake(&mut app, &language, &evt_tx, &controls);
                        let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                            language: language.clone(),
                            status: KernelStatus::Idle,
                        });
                        let _ = evt_tx.send(WorkerEvent::Executed { language, result });
                        let _ = evt_tx
                            .send(WorkerEvent::VariablesUpdated(app.workspace().list(None)));
                    }
                    Ok(_) => {}
                    Err(err) => {
                        refresh_control_and_handshake(&mut app, &language, &evt_tx, &controls);
                        let _ = evt_tx.send(WorkerEvent::Error {
                            context: format!("execute ({language})"),
                            message: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::RunFile { path, code } => {
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                let language = Language::from_extension(ext).unwrap_or(Language::Julia);
                let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                    language: language.clone(),
                    status: KernelStatus::Busy,
                });
                match app.dispatch(Command::RunFile(path, code)) {
                    Ok(Reply::Executed(result)) => {
                        refresh_control_and_handshake(&mut app, &language, &evt_tx, &controls);
                        let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                            language: language.clone(),
                            status: KernelStatus::Idle,
                        });
                        let _ = evt_tx.send(WorkerEvent::Executed { language, result });
                        let _ = evt_tx
                            .send(WorkerEvent::VariablesUpdated(app.workspace().list(None)));
                    }
                    Ok(_) => {}
                    Err(err) => {
                        refresh_control_and_handshake(&mut app, &language, &evt_tx, &controls);
                        let _ = evt_tx.send(WorkerEvent::Error {
                            context: format!("run file ({language})"),
                            message: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::Interrupt(language) => {
                let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                    language: language.clone(),
                    status: KernelStatus::Interrupting,
                });
                match app.dispatch(Command::InterruptKernel(language.clone())) {
                    Ok(_) => {
                        let _ = evt_tx.send(WorkerEvent::InterruptRequested { language });
                    }
                    Err(err) => {
                        let _ = evt_tx.send(WorkerEvent::Error {
                            context: format!("interrupt ({language})"),
                            message: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::Restart(language) => {
                let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                    language: language.clone(),
                    status: KernelStatus::Restarting,
                });
                match app.dispatch(Command::RestartKernel(language.clone())) {
                    Ok(_) => {
                        refresh_control_and_handshake(&mut app, &language, &evt_tx, &controls);
                        let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                            language: language.clone(),
                            status: KernelStatus::Idle,
                        });
                        let _ = evt_tx
                            .send(WorkerEvent::VariablesUpdated(app.workspace().list(None)));
                        let _ = evt_tx.send(WorkerEvent::KernelRestarted { language });
                    }
                    Err(err) => {
                        let _ = evt_tx.send(WorkerEvent::KernelStatusChanged {
                            language: language.clone(),
                            status: KernelStatus::Failed,
                        });
                        let _ = evt_tx.send(WorkerEvent::Error {
                            context: format!("restart ({language})"),
                            message: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::ToggleBreakpoint { path, line } => {
                match app.dispatch(Command::ToggleBreakpoint(path.clone(), line)) {
                    Ok(Reply::Breakpoint(enabled)) => {
                        let _ = evt_tx.send(WorkerEvent::BreakpointToggled {
                            path,
                            line,
                            enabled,
                        });
                    }
                    Ok(_) => {}
                    Err(err) => {
                        let _ = evt_tx.send(WorkerEvent::Error {
                            context: "breakpoint".into(),
                            message: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::QueryHandshake(language) => {
                refresh_control_and_handshake(&mut app, &language, &evt_tx, &controls);
            }
            WorkerCommand::TransferValue {
                source,
                source_name,
                target,
                target_name,
            } => {
                match app.dispatch(Command::TransferValue {
                    source: source.clone(),
                    source_name: source_name.clone(),
                    target: target.clone(),
                    target_name: target_name.clone(),
                }) {
                    Ok(Reply::ValueTransferred { bytes }) => {
                        refresh_control_and_handshake(&mut app, &source, &evt_tx, &controls);
                        refresh_control_and_handshake(&mut app, &target, &evt_tx, &controls);
                        let _ = evt_tx
                            .send(WorkerEvent::VariablesUpdated(app.workspace().list(None)));
                        let _ = evt_tx.send(WorkerEvent::ValueTransferred {
                            source,
                            source_name,
                            target,
                            target_name,
                            bytes,
                        });
                    }
                    Ok(_) => {}
                    Err(err) => {
                        let _ = evt_tx.send(WorkerEvent::TransferFailed {
                            source,
                            target,
                            message: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::Shutdown => {
                let _ = app.shutdown();
                break;
            }
        }
    }
}

fn refresh_control_and_handshake(
    app: &mut App,
    language: &Language,
    evt_tx: &Sender<WorkerEvent>,
    controls: &Arc<Mutex<HashMap<Language, Arc<dyn KernelControl>>>>,
) {
    if let Some(ctrl) = app.kernel_control(language) {
        if let Ok(mut guard) = controls.lock() {
            guard.insert(language.clone(), ctrl);
        }
    }
    if let Ok(Reply::Handshake(handshake)) = app.dispatch(Command::KernelHandshake(language.clone()))
    {
        let _ = evt_tx.send(WorkerEvent::HandshakeUpdated {
            language: language.clone(),
            handshake,
        });
    }
}

/// Map a lowercase [`scires_core::DomainEvent::KernelStatus`] label back to [`KernelStatus`].
#[must_use]
pub fn parse_kernel_status(label: &str) -> KernelStatus {
    match label {
        "starting" => KernelStatus::Starting,
        "handshaking" => KernelStatus::Handshaking,
        "idle" => KernelStatus::Idle,
        "busy" => KernelStatus::Busy,
        "interrupting" => KernelStatus::Interrupting,
        "restarting" => KernelStatus::Restarting,
        "failed" => KernelStatus::Failed,
        "stopped" => KernelStatus::Stopped,
        _ => KernelStatus::NotStarted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scires_core::Value;
    use scires_kernel::mock::EchoKernelFactory;
    use scires_kernel::{
        ExecuteRequest, Kernel, KernelCapabilities, KernelError, KernelFactory, KernelInfo, Output,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    fn mock_app() -> App {
        let mut app = App::default();
        app.register_kernel(Arc::new(EchoKernelFactory::new(Language::Julia)));
        app.register_kernel(Arc::new(EchoKernelFactory::new(Language::Python)));
        app
    }

    #[test]
    fn worker_executes_updates_variables_and_restarts_asynchronously() {
        let worker = AppWorker::spawn(mock_app());
        worker
            .send(WorkerCommand::Execute {
                language: Language::Julia,
                code: "x = 99".into(),
            })
            .unwrap();

        let mut saw_executed = false;
        let mut saw_var = false;
        for _ in 0..16 {
            let Some(evt) = worker.recv_timeout(Duration::from_secs(2)) else {
                break;
            };
            match evt {
                WorkerEvent::Executed { result, .. } => {
                    assert!(result
                        .outputs
                        .iter()
                        .any(|o| matches!(o, Output::Stdout(s) if s.contains("x = 99"))));
                    saw_executed = true;
                }
                WorkerEvent::VariablesUpdated(vars) => {
                    if vars
                        .iter()
                        .any(|v| v.name == "x" && v.value == Value::Int(99))
                    {
                        saw_var = true;
                    }
                }
                _ => {}
            }
            if saw_executed && saw_var {
                break;
            }
        }
        assert!(saw_executed && saw_var);

        worker
            .send(WorkerCommand::Restart(Language::Julia))
            .unwrap();
        let mut saw_restarted = false;
        let mut saw_empty_vars = false;
        for _ in 0..16 {
            let Some(evt) = worker.recv_timeout(Duration::from_secs(2)) else {
                break;
            };
            match evt {
                WorkerEvent::KernelRestarted { language } if language == Language::Julia => {
                    saw_restarted = true;
                }
                WorkerEvent::VariablesUpdated(vars) if vars.is_empty() => {
                    saw_empty_vars = true;
                }
                _ => {}
            }
            if saw_restarted && saw_empty_vars {
                break;
            }
        }
        assert!(saw_restarted && saw_empty_vars);
    }

    #[test]
    fn out_of_band_interrupt_unblocks_running_kernel() {
        struct BlockingControl(Arc<AtomicBool>);
        impl KernelControl for BlockingControl {
            fn interrupt(&self) -> Result<(), KernelError> {
                self.0.store(true, Ordering::SeqCst);
                Ok(())
            }
        }
        struct BlockingKernel {
            status: KernelStatus,
            interrupted: Arc<AtomicBool>,
        }
        impl Kernel for BlockingKernel {
            fn info(&self) -> KernelInfo {
                KernelInfo {
                    language: Language::Julia,
                    implementation: "blocking-mock".into(),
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
                if req.code == "sleep" {
                    let deadline = std::time::Instant::now() + Duration::from_secs(3);
                    while !self.interrupted.load(Ordering::SeqCst) {
                        if std::time::Instant::now() > deadline {
                            return Err(KernelError::Timeout("not interrupted".into()));
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                    return Err(KernelError::Interrupted);
                }
                Ok(ExecuteResult {
                    request_id: req.request_id.clone(),
                    execution_count: 1,
                    outputs: vec![Output::Stdout("ready".into())],
                })
            }
            fn interrupt(&mut self) -> Result<(), KernelError> {
                self.interrupted.store(true, Ordering::SeqCst);
                Ok(())
            }
            fn control(&self) -> Option<Arc<dyn KernelControl>> {
                Some(Arc::new(BlockingControl(Arc::clone(&self.interrupted))))
            }
            fn variables(&mut self) -> Result<Vec<Variable>, KernelError> {
                Ok(Vec::new())
            }
            fn shutdown(&mut self) -> Result<(), KernelError> {
                self.status = KernelStatus::Stopped;
                Ok(())
            }
            fn handshake(&self) -> KernelHandshake {
                KernelHandshake::new(self.info(), KernelCapabilities::default())
            }
        }
        struct BlockingFactory;
        impl KernelFactory for BlockingFactory {
            fn language(&self) -> Language {
                Language::Julia
            }
            fn create(&self) -> Result<Box<dyn Kernel>, KernelError> {
                Ok(Box::new(BlockingKernel {
                    status: KernelStatus::NotStarted,
                    interrupted: Arc::new(AtomicBool::new(false)),
                }))
            }
        }

        let mut app = App::default();
        app.register_kernel(Arc::new(BlockingFactory));
        let worker = AppWorker::spawn(app);

        // Warm up once so the out-of-band KernelControl handle is cached.
        worker
            .send(WorkerCommand::Execute {
                language: Language::Julia,
                code: "warmup".into(),
            })
            .unwrap();
        let mut warmed = false;
        for _ in 0..10 {
            if let Some(WorkerEvent::Executed { .. }) = worker.recv_timeout(Duration::from_secs(2))
            {
                warmed = true;
                break;
            }
        }
        assert!(warmed);

        // Start a blocking execution, then fire out-of-band interrupt while it runs.
        worker
            .send(WorkerCommand::Execute {
                language: Language::Julia,
                code: "sleep".into(),
            })
            .unwrap();
        thread::sleep(Duration::from_millis(30));
        worker.interrupt(&Language::Julia).unwrap();

        let mut saw_interrupted = false;
        for _ in 0..12 {
            if let Some(WorkerEvent::Error { message, .. }) =
                worker.recv_timeout(Duration::from_secs(2))
            {
                if message.contains("interrupted") {
                    saw_interrupted = true;
                    break;
                }
            }
        }
        assert!(saw_interrupted);
    }
}
