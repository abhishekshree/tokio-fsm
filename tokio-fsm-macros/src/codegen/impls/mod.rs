//! Split implementation renderers for the generated FSM runtime surface.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, Type};

use crate::validation::EventSpec;

mod handle;
mod helpers;
mod run;
mod spawn;
mod task;

pub use handle::render_handle_impl;
pub use helpers::render_fsm_private_helpers;
pub use run::render_run;
pub use spawn::render_spawn;
pub use task::{render_task_drop, render_task_impl};

/// Whether `ty` is the unit tuple, which lets generated constructors omit their
/// argument.
// shortcut: only the literal `()` spelling is recognized, upgrade to a
// normalized type check if unit aliases matter
fn is_unit_type(ty: &Type) -> bool {
    matches!(ty, Type::Tuple(tuple) if tuple.elems.is_empty())
}

/// Builds the payload pattern and the handler call arguments for an event.
fn payload_binding(event: &EventSpec) -> (TokenStream, TokenStream) {
    if event.payload_type().is_some() {
        (quote! { (payload) }, quote! { (payload) })
    } else {
        (quote! {}, quote! { () })
    }
}

/// Builds the match pattern listing every target allowed by `#[on(next = ..)]`.
fn allowed_targets_pattern(state_enum: &Ident, targets: &[Ident]) -> TokenStream {
    quote! { #(#state_enum::#targets)|* }
}
