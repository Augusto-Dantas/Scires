//! Application layer: use cases invoked by the UI (command pattern).
//!
//! The UI never touches domain crates directly; it sends [`Command`]s to [`App`] and
//! receives [`Reply`] values while subscribing to domain events via [`App::events`].
//!
//! # Examples
//!
//! ```
//! use std::sync::Arc;
//! use scires_app::{App, Command};
//! use scires_core::{Language, Value};
//! use scires_kernel::mock::EchoKernelFactory;
//!
//! let mut app = App::default();
//! app.register_kernel(Arc::new(EchoKernelFactory::new(Language::Julia)));
//! app.dispatch(Command::Execute {
//!     language: Language::Julia,
//!     code: "x = 42".into(),
//! })?;
//!
//! assert_eq!(app.workspace().get(&Language::Julia, "x"), Some(&Value::Int(42)));
//! # Ok::<(), scires_app::AppError>(())
//! ```

use scires_core::{EventBus, InMemoryEventBus, Language, Workspace};
use scires_debug::BreakpointStore;
use scires_kernel::{
    ExecuteRequest, ExecuteResult, KernelError, KernelFactory, KernelInterrupt, KernelManager,
};
use scires_plugin::{PluginError, PluginManifest, PluginRegistry};
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

/// Host version, used for plugin compatibility checks.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Application errors.
#[derive(Debug, Error)]
pub enum AppError {
    /// Kernel error.
    #[error(transparent)]
    Kernel(#[from] KernelError),
    /// Plugin error.
    #[error(transparent)]
    Plugin(#[from] PluginError),
    /// Debugger error.
    #[error(transparent)]
    Debug(#[from] scires_debug::DebugError),
    /// Workspace error.
    #[error(transparent)]
    Workspace(#[from] scires_core::WorkspaceError),
    /// File extension does not identify a supported language.
    #[error("no supported language for file extension `{0}`")]
    UnsupportedFileExtension(String),
}

/// User intents.
#[derive(Debug, Clone)]
pub enum Command {
    /// Run code in a language (console / "Run selection").
    Execute {
        /// Target language.
        language: Language,
        /// Source code.
        code: String,
    },
    /// Run a file; language must be detected from a supported extension.
    RunFile(PathBuf, String),
    /// Toggle a breakpoint.
    ToggleBreakpoint(PathBuf, u32),
    /// Clear workspace (optionally a single language).
    ClearWorkspace(Option<Language>),
    /// Restart a kernel.
    RestartKernel(Language),
    /// Install a plugin from manifest text.
    InstallPlugin(String),
}

/// Result of a command.
#[derive(Debug)]
pub enum Reply {
    /// Nothing to report.
    Ok,
    /// Execution result.
    Executed(ExecuteResult),
    /// Breakpoint is now set (`true`) or removed.
    Breakpoint(bool),
    /// Installed plugin id.
    PluginInstalled(String),
}

/// The application facade.
pub struct App {
    events: Arc<dyn EventBus>,
    workspace: Workspace,
    kernels: KernelManager,
    plugins: PluginRegistry,
    breakpoints: BreakpointStore,
}

impl Default for App {
    fn default() -> Self {
        Self::new(Arc::new(InMemoryEventBus::new()))
    }
}

impl App {
    /// Create the application with an event bus.
    pub fn new(events: Arc<dyn EventBus>) -> Self {
        Self {
            workspace: Workspace::new(events.clone()),
            kernels: KernelManager::new(events.clone()),
            plugins: PluginRegistry::new(VERSION.parse().expect("valid crate version")),
            breakpoints: BreakpointStore::new(),
            events,
        }
    }

    /// Event bus for UI subscription.
    pub fn events(&self) -> &Arc<dyn EventBus> {
        &self.events
    }

    /// Read-only workspace.
    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    /// Plugin registry.
    pub fn plugins(&self) -> &PluginRegistry {
        &self.plugins
    }

    /// Register a kernel factory (normally done by a language plugin on activation).
    pub fn register_kernel(&mut self, factory: Arc<dyn KernelFactory>) {
        self.kernels.register(factory);
    }

    /// Start a kernel so its interrupt handle can be acquired before execution begins.
    ///
    /// # Errors
    ///
    /// Returns an error if no kernel is registered or startup fails.
    pub fn start_kernel(&mut self, language: &Language) -> Result<(), AppError> {
        self.kernels.start(language)?;
        Ok(())
    }

    /// Get a thread-safe interrupt handle for an already-started kernel.
    pub fn kernel_interrupt_handle(&self, language: &Language) -> Option<Arc<dyn KernelInterrupt>> {
        self.kernels.interrupt_handle(language)
    }

    fn execute(&mut self, language: Language, code: String) -> Result<Reply, AppError> {
        let res = self
            .kernels
            .execute(&language, &ExecuteRequest::new(code))?;
        for v in self.kernels.variables(&language)? {
            self.workspace.set(v)?;
        }
        Ok(Reply::Executed(res))
    }

    /// Dispatch a command synchronously.
    ///
    /// Call blocking execution commands from a background thread in UI applications.
    /// Acquire a kernel's interrupt handle before dispatching execution and retain it on
    /// the UI/control thread.
    ///
    /// # Errors
    ///
    /// Propagates [`AppError`] from the underlying kernel, plugin registry,
    /// breakpoint store, or workspace.
    pub fn dispatch(&mut self, cmd: Command) -> Result<Reply, AppError> {
        match cmd {
            Command::Execute { language, code } => self.execute(language, code),
            Command::RunFile(path, code) => {
                let extension = path
                    .extension()
                    .map(|ext| format!(".{}", ext.to_string_lossy()))
                    .unwrap_or_else(|| "<none>".into());
                let lang = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .and_then(Language::from_extension)
                    .ok_or(AppError::UnsupportedFileExtension(extension))?;
                self.execute(lang, code)
            }
            Command::ToggleBreakpoint(p, l) => {
                Ok(Reply::Breakpoint(self.breakpoints.toggle(p, l)?))
            }
            Command::ClearWorkspace(l) => {
                self.workspace.clear(l.as_ref());
                Ok(Reply::Ok)
            }
            Command::RestartKernel(l) => {
                self.kernels.restart(&l)?;
                self.workspace.clear(Some(&l));
                Ok(Reply::Ok)
            }
            Command::InstallPlugin(src) => {
                let m = PluginManifest::from_toml(&src)?;
                let id = m.id.clone();
                self.plugins.install(m)?;
                Ok(Reply::PluginInstalled(id))
            }
        }
    }

    /// Graceful shutdown.
    pub fn shutdown(&mut self) -> Result<(), AppError> {
        self.kernels.shutdown_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scires_core::Value;
    use scires_kernel::mock::EchoKernelFactory;
    use scires_plugin::PluginState;

    #[test]
    fn julia_execution_updates_workspace() {
        let mut app = App::default();
        app.register_kernel(Arc::new(EchoKernelFactory::new(Language::Julia)));

        app.dispatch(Command::RunFile("analysis.jl".into(), "x = 1".into()))
            .unwrap();

        assert_eq!(
            app.workspace().get(&Language::Julia, "x"),
            Some(&Value::Int(1))
        );

        app.dispatch(Command::RestartKernel(Language::Julia))
            .unwrap();
        assert_eq!(app.workspace().len(), 0);
    }

    #[test]
    fn plugin_stays_enabled_until_an_activation_host_exists() {
        let mut app = App::default();
        app.register_kernel(Arc::new(EchoKernelFactory::new(Language::R)));
        let manifest = format!(
            "id = \"scires.r\"\nname = \"R\"\nversion = \"0.1.0\"\nscires = \"^{VERSION}\"\nruntime = \"declarative\"\nactivation = [\"onLanguage:r\"]"
        );
        app.dispatch(Command::InstallPlugin(manifest)).unwrap();
        assert_eq!(app.plugins().state("scires.r"), Some(&PluginState::Enabled));
        app.dispatch(Command::Execute {
            language: Language::R,
            code: "1".into(),
        })
        .unwrap();
        assert_eq!(app.plugins().state("scires.r"), Some(&PluginState::Enabled));
    }

    #[test]
    fn run_file_rejects_unknown_or_missing_extensions() {
        let mut app = App::default();
        app.register_kernel(Arc::new(EchoKernelFactory::new(Language::Julia)));

        for (path, extension) in [("notes.txt", ".txt"), ("script", "<none>")] {
            assert!(matches!(
                app.dispatch(Command::RunFile(path.into(), "x = 1".into())),
                Err(AppError::UnsupportedFileExtension(found)) if found == extension
            ));
        }
    }
}
