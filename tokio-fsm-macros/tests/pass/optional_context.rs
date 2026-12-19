use tokio_fsm::fsm;

#[fsm(initial = Idle)]
impl OptionalContextFsm {
    #[on(state = Idle, event = Start, next = Running)]
    async fn handle_start(&mut self) {}

    #[on(state = Running, event = Stop, next = Idle)]
    async fn handle_stop(&mut self) {}
}

fn main() {
    let _ = OptionalContextFsm::new();
}
