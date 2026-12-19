use proc_macro2::TokenStream;
use quote::quote;

use crate::validation::FsmStructure;

pub fn render_state_enum(fsm: &FsmStructure) -> TokenStream {
    let states: Vec<_> = fsm.states.iter().collect();
    let state_enum_name = fsm.state_enum_ident();

    if fsm.serde {
        quote! {
            ::tokio_fsm::__tokio_fsm_serde_derive! {
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
                pub enum #state_enum_name {
                    #(#states,)*
                }
            }
        }
    } else {
        quote! {
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
            pub enum #state_enum_name {
                #(#states,)*
            }
        }
    }
}

pub fn render_event_enum(fsm: &FsmStructure) -> TokenStream {
    let variants: Vec<TokenStream> = fsm
        .events
        .iter()
        .map(|event| {
            let event_name = event.name();
            if let Some(payload_type) = event.payload_type() {
                quote! { #event_name(#payload_type), }
            } else {
                quote! { #event_name, }
            }
        })
        .collect();

    let debug_arms: Vec<TokenStream> = fsm
        .events
        .iter()
        .map(|event| {
            let event_name = event.name();
            let event_name_str = event_name.to_string();
            if event.payload_type().is_some() {
                quote! {
                    Self::#event_name(_) => f.write_str(#event_name_str),
                }
            } else {
                quote! {
                    Self::#event_name => f.write_str(#event_name_str),
                }
            }
        })
        .collect();

    let event_enum_name = fsm.event_enum_ident();

    let event_enum = if fsm.serde {
        quote! {
            ::tokio_fsm::__tokio_fsm_serde_derive! {
                pub enum #event_enum_name {
                    #(#variants)*
                }
            }
        }
    } else {
        quote! {
            pub enum #event_enum_name {
                #(#variants)*
            }
        }
    };

    quote! {
        #event_enum

        impl ::std::fmt::Debug for #event_enum_name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                match self {
                    #(#debug_arms)*
                }
            }
        }
    }
}
