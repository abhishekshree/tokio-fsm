# Changelog

All notable user-facing changes to `tokio-fsm` will be documented in this file.

## Unreleased

### Added
- `impl<T> From<T> for Transition<T>`, so a state can be converted into a transition with `.into()`.
- `Task::abort()` and `Task::is_finished()` for controlling and observing the background FSM task.
- `WaitError`, returned by `wait_for_state` when the FSM stops before reaching the target state.
- `TaskResult<T, E>` alias for the spawned task future's output.
- The generated state enum now also derives `Hash`, `PartialOrd` and `Ord`.
- The generated FSM struct implements `Debug` (the context is omitted because it need not implement `Debug`), and unit-context machines also implement `Default`.

### Changed
- `Transition`, `TaskError`, and `ApplyError` are now `#[non_exhaustive]`; matches outside the crate need a wildcard arm.
- `wait_for_state` now returns `WaitError` instead of `tokio::sync::watch::error::RecvError`.
- `type Context` is now optional on the FSM impl; it defaults to `()`, and `new`, `spawn` and `spawn_with_token` take no context argument in that case.
- `type Error` is now optional on the FSM impl; it defaults to `std::convert::Infallible`.
- README rewritten around a single quick-start path.

### Fixed
- Generated code no longer emits `unreachable call` warnings when the FSM error type is `Infallible`.
- Generated `__apply_transition` no longer warns about an unused `old_state` when tracing is disabled.

## v0.3.3 to v0.4.0

### Fixed
- Improved proc-macro diagnostics: internal invariant failures now surface as structured compile errors instead of macro panics.
- Tightened handler validation: handlers must be `async fn`, and combining `#[on(...)]` with `#[on_timeout]` is rejected with a clear compile-time error.
- Corrected timeout and transition behavior: timeout-triggered transitions rearm correctly, and `Result<Transition<S>, E>` / transition-on-error forms continue to propagate as intended.
- Preserved shutdown semantics: `handle.shutdown()` no longer cancels the caller's `CancellationToken`, while parent-token cancellation still propagates and long-running handlers stop promptly.
- Improved generated runtime behavior: crate-local `tokio` re-exports avoid path hygiene issues and traced FSM execution no longer keeps span guards across `.await`.
- Hardened Axum example behavior: duplicate order IDs now return `409 Conflict`, and stop/shutdown no longer holds shared mutexes across task await points.

### Changed
- Expanded test coverage with deterministic timing paths and additional compile-fail UI checks for macro diagnostics.
- Optimized macro reachability validation to a single DFS traversal from the initial state.
- Continued macro/runtime codegen modularization with clearer contributor documentation around parse/validate/generate flow.
