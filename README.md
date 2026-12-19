# tokio-fsm

[![Crates.io](https://img.shields.io/crates/v/tokio-fsm.svg)](https://crates.io/crates/tokio-fsm)
[![Docs](https://docs.rs/tokio-fsm/badge.svg)](https://docs.rs/tokio-fsm)
[![CI](https://github.com/abhishekshree/tokio-fsm/actions/workflows/ci.yml/badge.svg)](https://github.com/abhishekshree/tokio-fsm/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

Async state machines that read like plain Rust.

Write your states, events, and `async fn` handlers on an `impl` block. `tokio-fsm` generates the types, checks the graph at compile time, and runs the handlers on Tokio. Your behavior stays ordinary Rust. The boilerplate writes itself.

## Quick start

Add `tokio-fsm` and `tokio` to your project. This is a complete machine:

```rust
use tokio_fsm::fsm;

#[derive(Debug, Default)]
pub struct Counter {
    value: usize,
}

#[fsm(initial = Idle)]
impl Job {
    type Context = Counter;

    #[on(state = Idle, event = Start, next = Running)]
    async fn start(&mut self) {
        self.context.value += 1;
    }

    #[on(state = Running, event = Stop, next = Idle)]
    async fn stop(&mut self) {}
}

#[tokio::main]
async fn main() {
    let mut fsm = Job::new(Counter::default());

    let state = fsm.apply(JobEvent::Start).await.unwrap();
    assert_eq!(state, JobState::Running);
    assert_eq!(fsm.context().value, 1);
}
```

That is the whole API for a standalone machine. The macro generates `JobState` and `JobEvent` from your attributes, plus `JobHandle` and `JobTask` when you spawn it.

Handlers can fail. Add `type Error = MyError;` and return `Result<(), MyError>`.

## Running it as a task

When the machine lives behind a request handler or in a shared map, spawn it. You get a cloneable handle and a `Task` that owns the machine:

```rust,no_run
use tokio_fsm::fsm;

#[derive(Debug, Default)]
pub struct Counter {
    value: usize,
}

#[fsm(initial = Idle)]
impl Job {
    type Context = Counter;

    #[on(state = Idle, event = Start, next = Running)]
    async fn start(&mut self) {
        self.context.value += 1;
    }
}

#[tokio::main]
async fn main() {
    let (handle, task) = Job::spawn(Counter::default());

    handle.apply(JobEvent::Start).await.unwrap();
    assert_eq!(handle.state(), JobState::Running);

    handle.shutdown();
    let context = task.await.unwrap();
    assert_eq!(context.value, 1);
}
```

`task` is `#[must_use]`: dropping it aborts the machine. Dropping every handle closes the queue and lets the machine finish cleanly. `handle.apply` resolves once the event has been processed, so callers see the resulting state without polling.

Spawning adds implicit bounds: `Context: Send + 'static`, `Error: Send + 'static` (plus `Clone` when a handler can fail), and `State`, `Event`, and every event payload `Send + 'static`. Standalone machines used through `new` and `apply` need none of these.

## Shutdown and cancellation

Spawned machines can be cancelled at every await point:

- `Job::spawn(context)` creates a fresh `CancellationToken` (`spawn()` when the context is `()`). `Job::spawn_with_token(context, token)` links the machine to a token you already own (`spawn_with_token(token)` for a unit context): the handle gets a child token, so cancelling your token stops the machine, while `handle.shutdown()` leaves your token untouched.
- `handle.shutdown()` cancels the machine's token, and `handle.token()` exposes it for observing or cancelling.
- An `apply` that is already queued resolves to `ApplyError::Interrupted` when the machine is cancelled or aborted; the handler future is dropped instead of running to completion. An `apply` still waiting to enqueue when the machine stops gets `ApplyError::Closed(event)`.
- Dropping the `Task` aborts the background task, and so does `Task::abort()`. Awaiting after `abort()` yields a cancelled `TaskError::Join` unless the task already finished; a dropped task cannot be awaited.
- Dropping the last handle closes the event queue: the machine drains queued events and then finishes cleanly. Once the machine has stopped, `apply` returns `ApplyError::Closed(event)`.

`Task::is_finished()` reports whether the background task has stopped, whether it completed, failed, or was aborted.

## Branching transitions

When one event can lead to different states, list them in `next` and return `Transition::to(...)`:

```rust,no_run
use tokio_fsm::{Transition, fsm};

#[derive(Debug, Default)]
pub struct Counter {
    value: usize,
}

#[fsm(initial = Idle)]
impl Job {
    type Context = Counter;

    #[on(state = Idle, event = Start, next = [Running, Failed])]
    async fn start(&mut self) -> Transition<JobState> {
        if self.context.value > 0 {
            Transition::to(JobState::Running)
        } else {
            Transition::to(JobState::Failed)
        }
    }
}

#[tokio::main]
async fn main() {
    let mut fsm = Job::new(Counter::default());
    let state = fsm.apply(JobEvent::Start).await.unwrap();
    assert_eq!(state, JobState::Failed);
}
```

## What the compiler catches

The macro refuses to compile a machine that has:

- A state that cannot be reached from the initial state.
- Two handlers for the same `(state, event)`.
- A handler that is not `async fn`, or an event used with inconsistent payload types.

At runtime, a handler that returns a state outside its `next` list yields `ApplyError::InvalidTransition`.

## Optional extras

Nothing is enabled by default. Add only what you need:

```text
#[fsm(initial = Idle, channel_size = 100, tracing = true, serde = true)]
```

- `channel_size` sets the spawned event queue capacity (default `100`).
- `tracing = true` requires the `tracing` feature and instruments the runtime.
- `serde = true` requires the `serde` feature and derives `Serialize`/`Deserialize` for generated states and events.

## Examples

See [`examples/axum_fsm`](examples/axum_fsm) for an order-processing service with HTTP routes and multiple machines, and [`examples/worker.rs`](examples/worker.rs) for a small job worker.

## License

MIT
