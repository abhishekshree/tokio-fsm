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
impl JobFsm {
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
    let mut fsm = JobFsm::new(Counter::default());

    let state = fsm.apply(JobFsmEvent::Start).await.unwrap();
    assert_eq!(state, JobFsmState::Running);
    assert_eq!(fsm.context().value, 1);
}
```

That is the whole API for a standalone machine. The macro generates `JobFsmState` and `JobFsmEvent` from your attributes, plus `JobFsmHandle` and `JobFsmTask` when you spawn it.

Handlers can fail. Add `type Error = MyError;` and return `Result<(), MyError>`.

## Running it as a task

When the machine lives behind a request handler or in a shared map, spawn it. You get a cloneable handle and a `Task` that owns the machine:

```rust,ignore
let (handle, task) = JobFsm::spawn(Counter::default());

handle.apply(JobFsmEvent::Start).await.unwrap();
assert_eq!(handle.state(), JobFsmState::Running);

handle.shutdown();
let context = task.await.unwrap();
```

`task` is `#[must_use]`: dropping it aborts the machine. Dropping every handle closes the queue and lets the machine finish cleanly. `handle.apply` resolves once the event has been processed, so callers see the resulting state without polling.

## Branching transitions

When one event can lead to different states, list them in `next` and return `Transition::to(...)`:

```rust,ignore
#[on(state = Idle, event = Start, next = [Running, Failed])]
async fn start(&mut self) -> Transition<JobFsmState> {
    if self.context.value > 0 {
        Transition::to(JobFsmState::Running)
    } else {
        Transition::to(JobFsmState::Failed)
    }
}
```

## What the compiler catches

The macro refuses to compile a machine that has:

- A state that cannot be reached from the initial state.
- Two handlers for the same `(state, event)`.
- A handler that returns a state not listed in its `next`.
- A handler that is not `async fn`, or an event used with inconsistent payload types.

## When not to use it

If you have three states and one `match`, a plain enum is simpler and has no macro overhead. `tokio-fsm` earns its place when the graph is large enough that dead states, forgotten transitions, and duplicate handlers become production bugs, or when many instances of the same machine sit behind shared handles.

## Optional extras

Nothing is enabled by default. Add only what you need:

```rust,ignore
#[fsm(initial = Idle, channel_size = 100, tracing = true, serde = true)]
```

- `channel_size` sets the spawned event queue capacity (default `100`).
- `tracing = true` requires the `tracing` feature and instruments the runtime.
- `serde = true` requires the `serde` feature and derives `Serialize`/`Deserialize` for generated states and events.
- `JobFsm::spawn_with_token(context, token)` links the machine to a `CancellationToken` you already own.

## Examples

See [`examples/axum_fsm`](examples/axum_fsm) for an order-processing service with HTTP routes and multiple machines, and [`examples/worker.rs`](examples/worker.rs) for a small job worker.

## License

MIT
