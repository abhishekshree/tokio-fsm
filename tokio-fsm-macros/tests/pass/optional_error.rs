use tokio_fsm::fsm;

pub struct Ctx;

#[fsm(initial = Idle)]
impl OptionalErrorFsm {
    type Context = Ctx;

    #[on(state = Idle, event = Start, next = Running)]
    async fn handle_start(&mut self) {}

    #[on(state = Running, event = Stop, next = Idle)]
    async fn handle_stop(&mut self) {}
}

fn main() {
    let _ = OptionalErrorFsm::new(Ctx);
}
