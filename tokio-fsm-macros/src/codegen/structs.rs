use proc_macro2::TokenStream;
use quote::quote;

use crate::{codegen::is_unit_type, validation::FsmStructure};

pub fn render_fsm_struct(fsm: &FsmStructure) -> TokenStream {
    let fsm_name = &fsm.fsm_name;
    let state_enum_name = fsm.state_enum_ident();
    let context_type = &fsm.context_type;

    let default_impl = if is_unit_type(context_type) {
        quote! {
            impl ::std::default::Default for #fsm_name {
                fn default() -> Self {
                    Self::new()
                }
            }
        }
    } else {
        quote! {}
    };

    quote! {
        /// The finite state machine structure.
        pub struct #fsm_name {
            state: #state_enum_name,
            context: #context_type,
        }

        // The context is omitted from the output: it does not have to implement Debug.
        impl ::std::fmt::Debug for #fsm_name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.debug_struct(stringify!(#fsm_name))
                    .field("state", &self.state)
                    .finish_non_exhaustive()
            }
        }

        #default_impl
    }
}

pub fn render_handle_struct(fsm: &FsmStructure) -> TokenStream {
    let handle_name = fsm.handle_ident();
    let event_enum_name = fsm.event_enum_ident();
    let state_enum_name = fsm.state_enum_ident();
    let command_name = fsm.command_enum_ident();
    let error_type = &fsm.error_type;

    quote! {
        enum #command_name {
            Event {
                event: #event_enum_name,
                reply: ::tokio_fsm::__private::tokio::sync::oneshot::Sender<Result<#state_enum_name, ::tokio_fsm::ApplyError<#event_enum_name, #state_enum_name, #error_type>>>,
            },
        }

        /// A handle to the running FSM for event application and state observation.
        #[derive(Clone)]
        pub struct #handle_name {
            event_tx: ::tokio_fsm::__private::tokio::sync::mpsc::Sender<#command_name>,
            state_rx: ::tokio_fsm::__private::tokio::sync::watch::Receiver<#state_enum_name>,
            token: ::tokio_fsm::__private::tokio_util::sync::CancellationToken,
        }
    }
}

pub fn render_task_struct(fsm: &FsmStructure) -> TokenStream {
    let task_name = fsm.task_ident();
    let context_type = &fsm.context_type;
    let error_type = &fsm.error_type;

    quote! {
        /// A handle to the background task running the FSM.
        /// Awaiting this will return the final context or an error.
        #[must_use = "FSM task must be retained or it will be aborted immediately"]
        pub struct #task_name {
            handle: ::tokio_fsm::__private::tokio::task::JoinHandle<Result<#context_type, #error_type>>,
        }
    }
}
