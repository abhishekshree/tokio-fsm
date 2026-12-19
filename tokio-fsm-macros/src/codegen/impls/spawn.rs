use proc_macro2::TokenStream;
use quote::quote;

use super::is_unit_type;
use crate::validation::FsmStructure;

pub fn render_spawn(fsm: &FsmStructure) -> TokenStream {
    let fsm_name = &fsm.fsm_name;
    let handle_name = fsm.handle_ident();
    let task_name = fsm.task_ident();
    let state_enum_name = fsm.state_enum_ident();
    let initial_state = &fsm.initial_state;
    let channel_size = fsm.channel_size;
    let context_type = &fsm.context_type;

    let token_type = quote! { ::tokio_fsm::__private::tokio_util::sync::CancellationToken };

    let (spawn_params, spawn_with_token_params, spawn_forward_args, context_value) =
        if is_unit_type(context_type) {
            (
                quote! {},
                quote! { token: #token_type },
                quote! { #token_type::new() },
                quote! { () },
            )
        } else {
            (
                quote! { context: #context_type },
                quote! { context: #context_type, token: #token_type },
                quote! { context, #token_type::new() },
                quote! { context },
            )
        };

    quote! {
        /// Spawns an FSM with a fresh cancellation token.
        #[must_use = "FSM task must be retained or it will be aborted immediately"]
        pub fn spawn(#spawn_params) -> (#handle_name, #task_name) {
            Self::spawn_with_token(#spawn_forward_args)
        }

        /// Spawns an FSM linked to a parent cancellation token.
        ///
        /// The generated handle owns a child token, so `handle.shutdown()`
        /// stops the FSM without cancelling the parent token.
        #[must_use = "FSM task must be retained or it will be aborted immediately"]
        pub fn spawn_with_token(#spawn_with_token_params) -> (#handle_name, #task_name) {
            let (event_tx, event_rx) = ::tokio_fsm::__private::tokio::sync::mpsc::channel(#channel_size);
            let (state_tx, state_rx) = ::tokio_fsm::__private::tokio::sync::watch::channel(#state_enum_name::#initial_state);

            let fsm = #fsm_name {
                state: #state_enum_name::#initial_state,
                context: #context_value,
            };

            let child_token = token.child_token();
            let handle_token = child_token.clone();
            let handle = ::tokio_fsm::__private::tokio::spawn(fsm.__run(event_rx, child_token, state_tx));

            (
                #handle_name {
                    event_tx,
                    state_rx,
                    token: handle_token,
                },
                #task_name { handle },
            )
        }
    }
}
