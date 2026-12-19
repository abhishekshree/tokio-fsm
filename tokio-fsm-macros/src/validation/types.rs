use syn::{Ident, Type};

/// A discovered event in the FSM.
#[derive(Debug, Clone, PartialEq)]
pub struct EventSpec {
    pub name: Ident,
    pub payload: Option<Type>,
}

impl EventSpec {
    pub fn from_parts(name: Ident, payload: Option<Type>) -> Self {
        Self { name, payload }
    }

    pub fn name(&self) -> &Ident {
        &self.name
    }

    pub fn payload_type(&self) -> Option<&Type> {
        self.payload.as_ref()
    }

    pub fn payload_description(&self) -> String {
        self.payload_type()
            .map(|ty| quote::quote!(#ty).to_string())
            .unwrap_or_else(|| "None".to_string())
    }
}

/// States a handler may transition to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionTargets {
    Static(Ident),
    Dynamic(Vec<Ident>),
}

impl TransitionTargets {
    pub fn states(&self) -> &[Ident] {
        match self {
            Self::Static(target) => std::slice::from_ref(target),
            Self::Dynamic(targets) => targets,
        }
    }

    pub fn static_target(&self) -> Option<&Ident> {
        match self {
            Self::Static(target) => Some(target),
            Self::Dynamic(_) => None,
        }
    }

    pub fn dynamic_targets(&self) -> Option<&[Ident]> {
        match self {
            Self::Static(_) => None,
            Self::Dynamic(targets) => Some(targets),
        }
    }
}

/// A handler method discovered in the FSM impl block.
#[derive(Debug, Clone)]
pub struct Handler {
    pub method: syn::ImplItemFn,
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
        targets: TransitionTargets,
        return_kind: HandlerReturnKind,
        source_states: Vec<Ident>,
    },
    Method,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerReturnKind {
    Unit,
    ResultUnit,
    Transition,
    ResultTransitionError,
}

/// The complete FSM structure after parsing and validation.
#[derive(Debug)]
pub struct FsmStructure {
    pub fsm_name: Ident,
    pub initial_state: Ident,
    pub channel_size: usize,
    pub context_type: Type,
    pub error_type: Type,
    pub states: Vec<Ident>,
    pub events: Vec<EventSpec>,
    pub handlers: Vec<Handler>,
    pub tracing: bool,
    pub serde: bool,
}
