//! Quill: launch work moved off the main thread
//! (docs/decisions/launch-graphics-workers.md): the graphics drivers are
//! loaded while the platform reads fonts and connects to the display.

use std::sync::{Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};

/// The worker loading the Vulkan drivers. Its instance keeps them loaded
/// until the first window has a device of its own.
static DRIVERS: Mutex<Option<JoinHandle<wgpu::Instance>>> = Mutex::new(None);

/// Starts loading the Vulkan drivers, which the first window otherwise waits
/// for. The drivers read the environment, so nothing may change it from here on.
pub fn prepare_drivers() {
    let mut drivers = DRIVERS.lock().unwrap_or_else(PoisonError::into_inner);
    if drivers.is_none() {
        *drivers = Builder::new()
            .name("gpui-prepare-gpu".into())
            .spawn(|| {
                let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                    backends: wgpu::Backends::VULKAN,
                    flags: wgpu::InstanceFlags::default(),
                    backend_options: wgpu::BackendOptions::default(),
                    memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
                    display: None,
                });
                gpui::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
                instance
            })
            .ok();
    }
}

/// Lets go of the prepared instance: the first window has its own.
pub(crate) fn release_drivers() {
    let worker = DRIVERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(worker) = worker {
        // Neither the wait nor the destruction belongs on the main thread. When
        // no thread can be started, the closure drops the handle, which lets
        // the worker drop its instance itself.
        let _ = Builder::new()
            .name("gpui-release-gpu".into())
            .spawn(move || drop(worker.join()));
    }
}
