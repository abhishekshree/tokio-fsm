//! Shared `TokenStream` builders and private FSM helper generation.

use proc_macro2::TokenStream;
use quote::quote;

use super::{allowed_targets_pattern, payload_binding};
use crate::{
    codegen::is_unit_type,
    validation::{FsmStructure, HandlerDispatch, HandlerKind},
};

pub fn render_fsm_private_helpers(fsm: &FsmStructure<'_>) -> TokenStream {
    let fsm_name = &fsm.fsm_name;
    let state_enum_name = fsm.state_enum_ident();
    let event_enum_name = fsm.event_enum_ident();
    let context_type = &fsm.context_type;
    let error_type = &fsm.error_type;
    let initial_state = &fsm.initial_state;
    let apply_arms = build_apply_arms(fsm);

    let new_fn = if is_unit_type(context_type) {
        quote! {
            /// Creates an FSM in its initial state.
            pub fn new() -> Self {
                #fsm_name {
                    state: #state_enum_name::#initial_state,
                    context: (),
                }
            }
        }
    } else {
        quote! {
            /// Creates an FSM in its initial state.
            pub fn new(context: #context_type) -> Self {
                #fsm_name {
                    state: #state_enum_name::#initial_state,
                    context,
                }
            }
        }
    };

    let tracing_log = if fsm.tracing {
        quote! {
            ::tokio_fsm::__private::tracing::info!(
                from = ?old_state,
                to = ?self.state,
                event = event_name,
                "Transition successful"
            );
        }
    } else {
        quote! {
            let _ = (event_name, old_state);
        }
    };

    quote! {
        #new_fn

        /// Returns the current state of the FSM.
        pub fn state(&self) -> #state_enum_name {
            self.state
        }

        /// Returns a shared reference to the FSM context.
        pub fn context(&self) -> &#context_type {
            &self.context
        }

        /// Returns a mutable reference to the FSM context.
        pub fn context_mut(&mut self) -> &mut #context_type {
            &mut self.context
        }

        /// Consumes the FSM and returns its context.
        pub fn into_context(self) -> #context_type {
            self.context
        }

        /// Applies an event directly to this FSM.
        #[allow(unreachable_code, clippy::diverging_sub_expression)]
        pub async fn apply(&mut self, event: #event_enum_name) -> Result<#state_enum_name, ::tokio_fsm::ApplyError<#event_enum_name, #state_enum_name, #error_type>> {
            match (self.state, event) {
                #(#apply_arms)*
                (state, event) => Err(::tokio_fsm::ApplyError::Unhandled { state, event }),
            }
        }

        fn __apply_transition(
            &mut self,
            next: #state_enum_name,
            event_name: &str,
        ) -> #state_enum_name {
            let old_state = self.state;
            self.state = next;
            #tracing_log
            self.state
        }

        fn __apply_transition_and_notify(
            &mut self,
            next: #state_enum_name,
            state_tx: &::tokio_fsm::__private::tokio::sync::watch::Sender<#state_enum_name>,
            event_name: &str,
        ) -> #state_enum_name {
            let state = self.__apply_transition(next, event_name);
            let _ = state_tx.send(state);
            state
        }
    }
}

fn build_apply_arms(fsm: &FsmStructure<'_>) -> Vec<TokenStream> {
    let mut arms = Vec::new();
    let event_enum = fsm.event_enum_ident();
    let state_enum = fsm.state_enum_ident();

    for handler in &fsm.handlers {
        let HandlerKind::Event {
            event,
            dispatch,
            source_states,
        } = &handler.kind
        else {
            continue;
        };

        let event_name = event.name();
        let event_name_str = event_name.to_string();
        let method_name = &handler.method.sig.ident;

        let (payload_pattern, payload_call) = payload_binding(event);

        let arm_inner = match dispatch {
            HandlerDispatch::Unit { target } => {
                quote! {
                    self.#method_name #payload_call.await;
                    Ok(self.__apply_transition(#state_enum::#target, #event_name_str))
                }
            }
            HandlerDispatch::ResultUnit { target } => {
                quote! {
                    match self.#method_name #payload_call.await {
                        Ok(()) => Ok(self.__apply_transition(#state_enum::#target, #event_name_str)),
                        Err(error) => Err(::tokio_fsm::ApplyError::HandlerFailed(error)),
                    }
                }
            }
            HandlerDispatch::Transition { targets } => {
                let allowed_targets = allowed_targets_pattern(&state_enum, targets);
                quote! {
                    let next = self.#method_name #payload_call.await.into_state();
                    match next {
                        #allowed_targets => Ok(self.__apply_transition(next, #event_name_str)),
                        state => Err(::tokio_fsm::ApplyError::InvalidTransition { state }),
                    }
                }
            }
            HandlerDispatch::ResultTransition { targets } => {
                let allowed_targets = allowed_targets_pattern(&state_enum, targets);
                quote! {
                    match self.#method_name #payload_call.await {
                        Ok(transition) => {
                            let next = transition.into_state();
                            match next {
                                #allowed_targets => Ok(self.__apply_transition(next, #event_name_str)),
                                state => Err(::tokio_fsm::ApplyError::InvalidTransition { state }),
                            }
                        }
                        Err(error) => Err(::tokio_fsm::ApplyError::HandlerFailed(error)),
                    }
                }
            }
        };

        for source_state in source_states {
            arms.push(quote! {
                (#state_enum::#source_state, #event_enum::#event_name #payload_pattern) => {
                    #arm_inner
                }
            });
        }
    }

    arms
}
