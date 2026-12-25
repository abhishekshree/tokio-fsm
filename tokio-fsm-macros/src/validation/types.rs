use syn::{Ident, Type};

/// A discovered event in the FSM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventSpec {
    pub name: Ident,
    pub payload: Option<Type>,
}

impl EventSpec {
    pub const fn from_parts(name: Ident, payload: Option<Type>) -> Self {
        Self { name, payload }
    }

    pub const fn name(&self) -> &Ident {
        &self.name
    }

    pub const fn payload_type(&self) -> Option<&Type> {
        self.payload.as_ref()
    }

    pub fn payload_description(&self) -> String {
        self.payload_type()
            .map_or_else(|| "None".to_string(), |ty| quote::quote!(#ty).to_string())
    }
}

/// A handler method discovered in the FSM impl block.
#[derive(Debug, Clone)]
pub struct Handler<'a> {
    pub method: &'a syn::ImplItemFn,
    pub kind: HandlerKind,
}

/// What a handler does: either it is bound to an event, or it is a plain
/// method kept in the generated impl unchanged.
// Handlers live in a short-lived Vec during expansion; boxing the large
// variant would only add indirection for no runtime benefit.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum HandlerKind {
    Event {
        event: EventSpec,
        dispatch: HandlerDispatch,
        source_states: Vec<Ident>,
    },
    Method,
}

/// How a handler returns and the states it may transition to.
#[derive(Debug, Clone)]
pub enum HandlerDispatch {
    Unit { target: Ident },
    ResultUnit { target: Ident },
    Transition { targets: Vec<Ident> },
    ResultTransition { targets: Vec<Ident> },
}

impl HandlerDispatch {
    pub fn target_states(&self) -> &[Ident] {
        match self {
            Self::Unit { target } | Self::ResultUnit { target } => std::slice::from_ref(target),
            Self::Transition { targets } | Self::ResultTransition { targets } => targets,
        }
    }
}

/// The complete FSM structure after parsing and validation.
#[derive(Debug)]
pub struct FsmStructure<'a> {
    pub fsm_name: Ident,
    pub initial_state: Ident,
    pub channel_size: usize,
    pub context_type: Type,
    pub error_type: Type,
    pub states: Vec<Ident>,
    pub events: Vec<EventSpec>,
    pub handlers: Vec<Handler<'a>>,
    pub tracing: bool,
    pub serde: bool,
}
