//! Quill: a renderer's pipelines are compiled side by side instead of one
//! after the other (docs/decisions/launch-graphics-workers.md). Only std, so
//! `scripts/test-side-by-side.sh` tests it on its own.

#[cfg(not(target_family = "wasm"))]
use std::thread::Builder;
use std::thread::{Scope, ScopedJoinHandle};

/// Something made on a worker of its own, or already made here.
pub(crate) enum Making<'scope, T> {
    Worker(ScopedJoinHandle<'scope, T>),
    Made(T),
}

impl<'scope, T> Making<'scope, T> {
    /// Runs `make` on a worker when `parallel` and one can be started, else
    /// right here.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn start<'env>(
        scope: &'scope Scope<'scope, 'env>,
        parallel: bool,
        make: impl Fn() -> T + Clone + Send + 'scope,
    ) -> Self
    where
        T: Send + 'scope,
    {
        if parallel {
            let on_worker = make.clone();
            let worker = Builder::new()
                .name("gpui-pipeline".into())
                .spawn_scoped(scope, on_worker);
            if let Ok(worker) = worker {
                return Self::Worker(worker);
            }
        }
        Self::Made(make())
    }

    /// The browser has no threads to spare, and its handles can't leave this
    /// one.
    #[cfg(target_family = "wasm")]
    pub(crate) fn start<'env>(
        _scope: &'scope Scope<'scope, 'env>,
        _parallel: bool,
        make: impl Fn() -> T + Clone + 'scope,
    ) -> Self {
        Self::Made(make())
    }

    /// The finished value. A panic on the worker goes on here, as if `make`
    /// had run on this thread.
    pub(crate) fn finish(self) -> T {
        match self {
            Self::Worker(worker) => worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            Self::Made(made) => made,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Making;

    #[test]
    fn a_worker_panic_goes_on_where_it_is_finished() {
        let ended = std::panic::catch_unwind(|| {
            std::thread::scope(|scope| {
                Making::start(scope, true, || -> i32 { panic!("driver") }).finish()
            })
        });
        assert!(ended.is_err());
    }

    #[test]
    fn workers_and_inline_make_the_same_values_in_order() {
        for parallel in [true, false] {
            let made = std::thread::scope(|scope| {
                let making: Vec<_> = (0..16)
                    .map(|n| Making::start(scope, parallel, move || n * n))
                    .collect();
                making.into_iter().map(Making::finish).collect::<Vec<i32>>()
            });
            assert_eq!(made, (0..16).map(|n| n * n).collect::<Vec<i32>>());
        }
    }
}
