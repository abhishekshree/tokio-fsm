use syn::{Error, FnArg, GenericArgument, ImplItem, ItemImpl, PathArguments, ReturnType, Type};

use super::types::{EventSpec, FsmStructure, Handler, HandlerDispatch, HandlerKind};
use crate::attrs;

impl<'a> Handler<'a> {
    /// Parse a method into a Handler with all semantic fields derived.
    pub fn parse(method: &'a syn::ImplItemFn) -> syn::Result<Self> {
        if method.sig.asyncness.is_none() {
            return Err(Error::new_spanned(
                &method.sig.ident,
                "FSM handlers must be declared as async fn",
            ));
        }

        let mut event: Option<EventSpec> = None;
        let mut source_states = Vec::new();
        let mut target_names: Option<Vec<syn::Ident>> = None;

        for attr in &method.attrs {
            if attr.path().is_ident("on") {
                let on_attr = attrs::OnAttr::parse(attr)?;
                let payload_type = match method.sig.inputs.get(1) {
                    Some(FnArg::Typed(pat_type)) => Some((*pat_type.ty).clone()),
                    _ => None,
                };
                // Multiple #[on(...)] attributes are allowed for multi-state
                // handlers.
                if source_states.contains(&on_attr.state) {
                    return Err(Error::new_spanned(
                        attr,
                        format!(
                            "Duplicate #[on] source state '{}' on handler '{}'",
                            on_attr.state, method.sig.ident
                        ),
                    ));
                }
                source_states.push(on_attr.state);
                if let Some(existing_event) = &event {
                    if existing_event.name() != &on_attr.event {
                        return Err(Error::new_spanned(
                            &on_attr.event,
                            format!(
                                "Handler method '{}' handles multiple different events: '{}' and '{}'",
                                method.sig.ident,
                                existing_event.name(),
                                on_attr.event
                            ),
                        ));
                    }
                } else {
                    event = Some(EventSpec::from_parts(on_attr.event, payload_type));
                }
                if let Some(existing_targets) = &target_names {
                    let next_states: Vec<_> =
                        on_attr.next.iter().map(ToString::to_string).collect();
                    let existing_states: Vec<_> =
                        existing_targets.iter().map(ToString::to_string).collect();
                    if next_states != existing_states {
                        return Err(Error::new_spanned(
                            attr,
                            "Multiple #[on] attributes on one handler must use the same next states",
                        ));
                    }
                } else {
                    target_names = Some(on_attr.next);
                }
            } else if attr.path().is_ident("on_timeout") || attr.path().is_ident("state_timeout") {
                return Err(Error::new_spanned(
                    attr,
                    "timeout attributes were removed; model timeout events explicitly",
                ));
            }
        }

        let kind = match event {
            Some(event) => {
                let target_names = target_names.ok_or_else(|| {
                    Error::new_spanned(
                        &method.sig.ident,
                        "Internal macro error: missing parsed target states for event handler",
                    )
                })?;
                let dispatch =
                    parse_transition_targets(&method.sig.output, target_names, &method.sig.ident)?;
                HandlerKind::Event {
                    event,
                    dispatch,
                    source_states,
                }
            }
            None => HandlerKind::Method,
        };

        Ok(Self { method, kind })
    }
}

fn parse_transition_targets(
    output: &ReturnType,
    target_names: Vec<syn::Ident>,
    method_name: &syn::Ident,
) -> syn::Result<HandlerDispatch> {
    let return_type = match output {
        ReturnType::Type(_, ty) => ty.as_ref(),
        ReturnType::Default => {
            return Ok(HandlerDispatch::Unit {
                target: single_target(target_names, method_name)?,
            });
        }
    };

    parse_dispatch(return_type, target_names, method_name)
}

fn parse_dispatch(
    ty: &Type,
    target_names: Vec<syn::Ident>,
    method_name: &syn::Ident,
) -> syn::Result<HandlerDispatch> {
    if matches!(ty, Type::Tuple(tuple) if tuple.elems.is_empty()) {
        return Ok(HandlerDispatch::Unit {
            target: single_target(target_names, method_name)?,
        });
    }

    let Type::Path(path) = ty else {
        return Err(invalid_return_type(ty));
    };
    let Some(segment) = path.path.segments.last() else {
        return Err(invalid_return_type(ty));
    };

    if segment.ident == "Transition" {
        ensure_transition_state(ty)?;
        Ok(HandlerDispatch::Transition {
            targets: target_names,
        })
    } else if segment.ident == "Result" {
        parse_result_dispatch(segment, ty, target_names, method_name)
    } else {
        Err(invalid_return_type(ty))
    }
}

fn single_target(
    target_names: Vec<syn::Ident>,
    method_name: &syn::Ident,
) -> syn::Result<syn::Ident> {
    match target_names.as_slice() {
        [target] => Ok(target.clone()),
        _ => Err(Error::new_spanned(
            method_name,
            "handlers returning () or Result<(), E> must declare exactly one next state",
        )),
    }
}

fn invalid_return_type(ty: &Type) -> Error {
    Error::new_spanned(
        ty,
        "FSM handlers must return (), Result<(), E>, Transition<State>, or Result<Transition<State>, E>",
    )
}

fn parse_result_dispatch(
    segment: &syn::PathSegment,
    ty: &Type,
    target_names: Vec<syn::Ident>,
    method_name: &syn::Ident,
) -> syn::Result<HandlerDispatch> {
    let invalid = || {
        Error::new_spanned(
            ty,
            "Result handlers must return Result<(), E> or Result<Transition<State>, E>",
        )
    };

    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return Err(invalid());
    };

    let type_args: Vec<&Type> = args
        .args
        .iter()
        .filter_map(|arg| match arg {
            GenericArgument::Type(inner_ty) => Some(inner_ty),
            _ => None,
        })
        .collect();

    let &[state, _error] = type_args.as_slice() else {
        return Err(invalid());
    };

    if matches!(state, Type::Tuple(tuple) if tuple.elems.is_empty()) {
        return Ok(HandlerDispatch::ResultUnit {
            target: single_target(target_names, method_name)?,
        });
    }

    ensure_transition_state(state).map_err(|_| {
        Error::new_spanned(
            state,
            "Result handlers must return Result<(), E> or Result<Transition<State>, E>",
        )
    })?;
    Ok(HandlerDispatch::ResultTransition {
        targets: target_names,
    })
}

fn ensure_transition_state(ty: &Type) -> syn::Result<()> {
    let invalid = || Error::new_spanned(ty, "Expected Transition<State>");

    let Type::Path(path) = ty else {
        return Err(invalid());
    };
    let Some(segment) = path.path.segments.last() else {
        return Err(invalid());
    };
    if segment.ident != "Transition" {
        return Err(invalid());
    }
    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return Err(invalid());
    };

    let type_args = args
        .args
        .iter()
        .filter(|arg| matches!(arg, GenericArgument::Type(_)))
        .count();

    if type_args == 1 {
        Ok(())
    } else {
        Err(invalid())
    }
}

impl<'a> FsmStructure<'a> {
    /// Parse the impl block and extract the complete FSM structure.
    pub fn parse(args: attrs::FsmArgs, impl_block: &'a ItemImpl) -> syn::Result<Self> {
        let fsm_name = match &*impl_block.self_ty {
            Type::Path(path) => path
                .path
                .segments
                .last()
                .ok_or_else(|| Error::new_spanned(&impl_block.self_ty, "Expected FSM type name"))?
                .ident
                .clone(),
            _ => {
                return Err(Error::new_spanned(
                    &impl_block.self_ty,
                    "Expected type path for FSM",
                ));
            }
        };

        let initial_state = args.initial;

        let mut context_type = None;
        let mut error_type = None;
        let mut handlers = Vec::new();
        let mut events: Vec<EventSpec> = Vec::new();
        let mut states: Vec<syn::Ident> = vec![initial_state.clone()];

        for item in &impl_block.items {
            match item {
                ImplItem::Type(ty) => {
                    if ty.ident == "Context" {
                        context_type = Some(ty.ty.clone());
                    } else if ty.ident == "Error" {
                        error_type = Some(ty.ty.clone());
                    }
                }
                ImplItem::Fn(method) => {
                    let handler = Handler::parse(method)?;

                    if let HandlerKind::Event {
                        event,
                        dispatch,
                        source_states,
                    } = &handler.kind
                    {
                        for state in dispatch.target_states().iter().chain(source_states) {
                            if !states.contains(state) {
                                states.push(state.clone());
                            }
                        }

                        if let Some(existing_event) = events
                            .iter()
                            .find(|existing| existing.name() == event.name())
                        {
                            if existing_event != event {
                                let expected = existing_event.payload_description();
                                let actual = event.payload_description();
                                return Err(Error::new_spanned(
                                    event.name(),
                                    format!(
                                        "Event '{}' has inconsistent payload types across handlers: expected '{}', found '{}'",
                                        event.name(),
                                        expected,
                                        actual
                                    ),
                                ));
                            }
                        } else {
                            events.push(event.clone());
                        }
                    }

                    handlers.push(handler);
                }
                _ => {}
            }
        }

        let context_type = context_type.unwrap_or_else(|| syn::parse_quote!(()));
        // Infallible is the common case; only ask for `type Error` when needed.
        let error_type =
            error_type.unwrap_or_else(|| syn::parse_quote!(::std::convert::Infallible));

        let fsm = Self {
            fsm_name,
            initial_state,
            channel_size: args.channel_size,
            context_type,
            error_type,
            states,
            events,
            handlers,
            tracing: args.tracing,
            serde: args.serde,
        };

        fsm.validate()?;

        Ok(fsm)
    }
}
