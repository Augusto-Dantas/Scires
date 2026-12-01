use crate::{
    ExecuteRequest, ExecuteResult, Kernel, KernelError, KernelFactory, KernelInterrupt,
    KernelStatus,
};
use scires_core::{DomainEvent, EventBus, Language, Variable};
use std::collections::HashMap;
use std::sync::Arc;

/// Owns factories and running kernels; routes requests by language.
/// Kernels are started lazily on first use.
pub struct KernelManager {
    factories: HashMap<Language, Arc<dyn KernelFactory>>,
    running: HashMap<Language, Box<dyn Kernel>>,
    events: Arc<dyn EventBus>,
}

impl KernelManager {
    /// Create an empty manager.
    pub fn new(events: Arc<dyn EventBus>) -> Self {
        Self {
            factories: HashMap::new(),
            running: HashMap::new(),
            events,
        }
    }

    /// Register (or replace) a factory. Returns the previous one, if any.
    pub fn register(&mut self, factory: Arc<dyn KernelFactory>) -> Option<Arc<dyn KernelFactory>> {
        self.factories.insert(factory.language(), factory)
    }

    /// Unregister a factory, shutting down its running kernel.
    pub fn unregister(&mut self, language: &Language) -> Result<(), KernelError> {
        self.shutdown(language)?;
        self.factories.remove(language);
        Ok(())
    }

    /// Languages with a registered factory, sorted.
    pub fn available(&self) -> Vec<Language> {
        let mut v: Vec<_> = self.factories.keys().cloned().collect();
        v.sort();
        v
    }

    /// Status of the kernel for `language`.
    pub fn status(&self, language: &Language) -> KernelStatus {
        self.running
            .get(language)
            .map_or(KernelStatus::NotStarted, |k| k.status())
    }

    /// Start a kernel if needed, without executing code.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Unsupported`] if no factory is registered, or
    /// [`KernelError::Startup`] if the kernel fails to start.
    pub fn start(&mut self, language: &Language) -> Result<(), KernelError> {
        self.kernel(language).map(|_| ())
    }

    /// Clone the running kernel's out-of-band interrupt handle.
    ///
    /// Callers can retain this handle while execution runs on a separate thread.
    pub fn interrupt_handle(&self, language: &Language) -> Option<Arc<dyn KernelInterrupt>> {
        self.running
            .get(language)
            .map(|kernel| kernel.interrupt_handle())
    }

    fn kernel(&mut self, language: &Language) -> Result<&mut Box<dyn Kernel>, KernelError> {
        if !self.running.contains_key(language) {
            let factory = self
                .factories
                .get(language)
                .ok_or_else(|| KernelError::Unsupported(language.clone()))?;
            let mut k = factory.create()?;
            k.start()?;
            self.running.insert(language.clone(), k);
            self.publish_status(language, "idle");
        }
        Ok(self.running.get_mut(language).expect("just inserted"))
    }

    fn publish_status(&self, language: &Language, status: &str) {
        self.events.publish(DomainEvent::KernelStatus {
            language: language.clone(),
            status: status.into(),
        });
    }

    /// Execute code in the kernel for `language`, starting it if needed.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Unsupported`] if no factory is registered for `language`,
    /// [`KernelError::Startup`] if lazy startup fails, or [`KernelError::Execution`] if
    /// the evaluated code raises an error.
    pub fn execute(
        &mut self,
        language: &Language,
        req: &ExecuteRequest,
    ) -> Result<ExecuteResult, KernelError> {
        self.kernel(language)?.execute(req)
    }

    /// Variables of a language's kernel.
    pub fn variables(&mut self, language: &Language) -> Result<Vec<Variable>, KernelError> {
        self.kernel(language)?.variables()
    }

    /// Interrupt a running kernel (no-op if not started).
    pub fn interrupt(&self, language: &Language) -> Result<(), KernelError> {
        match self.interrupt_handle(language) {
            Some(handle) => handle.interrupt(),
            None => Ok(()),
        }
    }

    /// Shut down a kernel (no-op if not started).
    pub fn shutdown(&mut self, language: &Language) -> Result<(), KernelError> {
        if let Some(mut k) = self.running.remove(language) {
            k.shutdown()?;
            self.publish_status(language, "dead");
        }
        Ok(())
    }

    /// Restart a kernel: shutdown, clear its workspace namespace, start fresh.
    pub fn restart(&mut self, language: &Language) -> Result<(), KernelError> {
        self.shutdown(language)?;
        self.events
            .publish(DomainEvent::WorkspaceCleared(Some(language.clone())));
        self.kernel(language).map(|_| ())
    }

    /// Shut down every kernel.
    pub fn shutdown_all(&mut self) -> Result<(), KernelError> {
        let langs: Vec<_> = self.running.keys().cloned().collect();
        langs.iter().try_for_each(|l| self.shutdown(l))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::EchoKernelFactory;
    use crate::Output;
    use scires_core::InMemoryEventBus;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Barrier;
    use std::thread;

    fn manager() -> KernelManager {
        let mut m = KernelManager::new(Arc::new(InMemoryEventBus::new()));
        m.register(Arc::new(EchoKernelFactory::new(Language::Julia)));
        m
    }

    #[test]
    fn lazily_starts_and_executes() {
        let mut m = manager();
        assert_eq!(m.status(&Language::Julia), KernelStatus::NotStarted);
        let r = m
            .execute(&Language::Julia, &ExecuteRequest::new("1+1"))
            .unwrap();
        assert_eq!(r.execution_count, 1);
        assert_eq!(r.outputs, vec![Output::Stdout("1+1".into())]);
        assert_eq!(m.status(&Language::Julia), KernelStatus::Idle);
    }

    #[test]
    fn unsupported_language() {
        let mut m = manager();
        let e = m
            .execute(&Language::R, &ExecuteRequest::new("x"))
            .unwrap_err();
        assert_eq!(e, KernelError::Unsupported(Language::R));
    }

    #[test]
    fn restart_resets_counter() {
        let mut m = manager();
        m.execute(&Language::Julia, &ExecuteRequest::new("a"))
            .unwrap();
        m.restart(&Language::Julia).unwrap();
        let r = m
            .execute(&Language::Julia, &ExecuteRequest::new("b"))
            .unwrap();
        assert_eq!(r.execution_count, 1);
    }

    struct BlockingKernelFactory {
        started: Arc<Barrier>,
        interrupted: Arc<AtomicBool>,
    }

    impl KernelFactory for BlockingKernelFactory {
        fn language(&self) -> Language {
            Language::Julia
        }

        fn create(&self) -> Result<Box<dyn Kernel>, KernelError> {
            Ok(Box::new(BlockingKernel {
                started: self.started.clone(),
                interrupted: self.interrupted.clone(),
            }))
        }
    }

    struct BlockingKernel {
        started: Arc<Barrier>,
        interrupted: Arc<AtomicBool>,
    }

    struct BlockingKernelInterrupt(Arc<AtomicBool>);

    impl KernelInterrupt for BlockingKernelInterrupt {
        fn interrupt(&self) -> Result<(), KernelError> {
            self.0.store(true, Ordering::Release);
            Ok(())
        }
    }

    impl Kernel for BlockingKernel {
        fn info(&self) -> crate::KernelInfo {
            crate::KernelInfo {
                language: Language::Julia,
                implementation: "blocking-test".into(),
                language_version: "0".into(),
            }
        }

        fn status(&self) -> KernelStatus {
            KernelStatus::Idle
        }

        fn start(&mut self) -> Result<(), KernelError> {
            Ok(())
        }

        fn interrupt_handle(&self) -> Arc<dyn KernelInterrupt> {
            Arc::new(BlockingKernelInterrupt(self.interrupted.clone()))
        }

        fn execute(&mut self, _req: &ExecuteRequest) -> Result<ExecuteResult, KernelError> {
            self.started.wait();
            while !self.interrupted.load(Ordering::Acquire) {
                thread::yield_now();
            }
            Err(KernelError::Interrupted)
        }

        fn variables(&mut self) -> Result<Vec<Variable>, KernelError> {
            Ok(Vec::new())
        }

        fn shutdown(&mut self) -> Result<(), KernelError> {
            Ok(())
        }
    }

    #[test]
    fn interrupt_handle_can_interrupt_execution_from_another_thread() {
        let started = Arc::new(Barrier::new(2));
        let interrupted = Arc::new(AtomicBool::new(false));
        let mut manager = KernelManager::new(Arc::new(InMemoryEventBus::new()));
        manager.register(Arc::new(BlockingKernelFactory {
            started: started.clone(),
            interrupted,
        }));
        manager.start(&Language::Julia).unwrap();
        let interrupt = manager.interrupt_handle(&Language::Julia).unwrap();

        let execution =
            thread::spawn(move || manager.execute(&Language::Julia, &ExecuteRequest::new("wait")));
        started.wait();
        interrupt.interrupt().unwrap();

        assert_eq!(execution.join().unwrap(), Err(KernelError::Interrupted));
    }
}
