//! Rendering for the generated event loop.

use proc_macro2::TokenStream;
use quote::quote;

use super::{allowed_targets_pattern, payload_binding};
use crate::validation::{FsmStructure, HandlerDispatch, HandlerKind};

pub fn render_run(fsm: &FsmStructure<'_>) -> TokenStream {
    let command_enum_name = fsm.command_enum_ident();
    let state_enum_name = fsm.state_enum_ident();
    let context_type = &fsm.context_type;
    let error_type = &fsm.error_type;
    let fsm_name_str = fsm.fsm_name.to_string();

    let event_arms = build_event_arms(fsm);

    let tracing_span = if fsm.tracing {
        quote! {
            let span = ::tokio_fsm::__private::tracing::info_span!("fsm", name = #fsm_name_str);
        }
    } else {
        quote! {}
    };

    let run_loop_await = if fsm.tracing {
        quote! {
            use ::tokio_fsm::__private::tracing::Instrument as _;
            run_loop.instrument(span).await
        }
    } else {
        quote! {
            run_loop.await
        }
    };

    let tracing_cancellation = if fsm.tracing {
        quote! {
            ::tokio_fsm::__private::tracing::info!("FSM received external cancellation");
        }
    } else {
        quote! {}
    };

    quote! {
        // Error arms are required for fallible handlers but uninhabited when
        // `type Error = Infallible`, which lints as unreachable.
        #[allow(unreachable_code, clippy::diverging_sub_expression)]
        async fn __run(
            mut self,
            mut events: ::tokio_fsm::__private::tokio::sync::mpsc::Receiver<#command_enum_name>,
            token: ::tokio_fsm::__private::tokio_util::sync::CancellationToken,
            state_tx: ::tokio_fsm::__private::tokio::sync::watch::Sender<#state_enum_name>,
        ) -> Result<#context_type, #error_type> {
            #tracing_span

            let run_loop = async move {
                loop {
                    ::tokio_fsm::__private::tokio::select! {
                        _ = token.cancelled() => {
                            #tracing_cancellation
                            return Ok(self.context);
                        }
                        command = events.recv() => {
                            let Some(command) = command else { break };
                            let #command_enum_name::Event { event, reply } = command;
                            match (self.state, event) {
                                #(#event_arms)*
                                (state, event) => {
                                    let _ = reply.send(Err(::tokio_fsm::ApplyError::Unhandled { state, event }));
                                }
                            }
                        }
                    }
                }

                Ok(self.context)
            };

            #run_loop_await
        }
    }
}

fn build_event_arms(fsm: &FsmStructure<'_>) -> Vec<TokenStream> {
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
        let arm_inner = build_dispatch_body(
            dispatch,
            &state_enum,
            method_name,
            &payload_call,
            &event_name_str,
        );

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

fn build_dispatch_body(
    dispatch: &HandlerDispatch,
    state_enum: &syn::Ident,
    method_name: &syn::Ident,
    payload_call: &TokenStream,
    event_name_str: &str,
) -> TokenStream {
    match dispatch {
        HandlerDispatch::Unit { target } => {
            quote! {
                ::tokio_fsm::__private::tokio::select! {
                    _ = token.cancelled() => {
                        let _ = reply.send(Err(::tokio_fsm::ApplyError::Interrupted));
                        return Ok(self.context);
                        }
                    result = self.#method_name #payload_call => result,
                };
                let state = self.__apply_transition_and_notify(#state_enum::#target, &state_tx, #event_name_str);
                let _ = reply.send(Ok(state));
            }
        }
        HandlerDispatch::ResultUnit { target } => {
            quote! {
                let result = ::tokio_fsm::__private::tokio::select! {
                    _ = token.cancelled() => {
                        let _ = reply.send(Err(::tokio_fsm::ApplyError::Interrupted));
                        return Ok(self.context);
                    }
                    result = self.#method_name #payload_call => result,
                };
                match result {
                    Ok(()) => {
                        let state = self.__apply_transition_and_notify(#state_enum::#target, &state_tx, #event_name_str);
                        let _ = reply.send(Ok(state));
                    }
                    Err(error) => {
                        let _ = reply.send(Err(::tokio_fsm::ApplyError::HandlerFailed(error.clone())));
                        return Err(error);
                    }
                }
            }
        }
        HandlerDispatch::Transition { targets } => {
            let allowed_targets = allowed_targets_pattern(state_enum, targets);
            quote! {
                let transition = ::tokio_fsm::__private::tokio::select! {
                    _ = token.cancelled() => {
                        let _ = reply.send(Err(::tokio_fsm::ApplyError::Interrupted));
                        return Ok(self.context);
                    }
                    result = self.#method_name #payload_call => result,
                };
                let next = transition.into_state();
                match next {
                    #allowed_targets => {
                        let state = self.__apply_transition_and_notify(next, &state_tx, #event_name_str);
                        let _ = reply.send(Ok(state));
                    }
                    state => {
                        let _ = reply.send(Err(::tokio_fsm::ApplyError::InvalidTransition { state }));
                    }
                }
            }
        }
        HandlerDispatch::ResultTransition { targets } => {
            let allowed_targets = allowed_targets_pattern(state_enum, targets);
            quote! {
                let result = ::tokio_fsm::__private::tokio::select! {
                    _ = token.cancelled() => {
                        let _ = reply.send(Err(::tokio_fsm::ApplyError::Interrupted));
                        return Ok(self.context);
                    }
                    result = self.#method_name #payload_call => result,
                };
                match result {
                    Ok(transition) => {
                        let next = transition.into_state();
                        match next {
                            #allowed_targets => {
                                let state = self.__apply_transition_and_notify(next, &state_tx, #event_name_str);
                                let _ = reply.send(Ok(state));
                            }
                            state => {
                                let _ = reply.send(Err(::tokio_fsm::ApplyError::InvalidTransition { state }));
                            }
                        }
                    }
                    Err(error) => {
                        let _ = reply.send(Err(::tokio_fsm::ApplyError::HandlerFailed(error.clone())));
                        return Err(error);
                    }
                }
            }
        }
    }
}
