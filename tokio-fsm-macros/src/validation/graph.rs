use std::collections::BTreeMap;

use syn::Ident;

use super::{
    types::{FsmStructure, HandlerKind},
    validator::{GraphDiagnostic, validate_graph},
};

impl FsmStructure<'_> {
    /// Validate the FSM graph for reachability and semantic correctness.
    pub fn validate(&self) -> syn::Result<()> {
        self.check_duplicate_handlers()?;

        let edges = self.to_edges()?;
        let diagnostics = validate_graph(&self.initial_state, &self.states, &edges);

        let mut errors: Option<syn::Error> = None;

        for diagnostic in diagnostics {
            let error = self.graph_diagnostic_to_error(diagnostic);
            match &mut errors {
                Some(errors) => errors.combine(error),
                None => errors = Some(error),
            }
        }

        if let Some(error) = errors {
            return Err(error);
        }

        Ok(())
    }

    fn check_duplicate_handlers(&self) -> syn::Result<()> {
        let mut seen: BTreeMap<(&Ident, &Ident), &Ident> = BTreeMap::new();

        for handler in &self.handlers {
            let HandlerKind::Event {
                event,
                source_states,
                ..
            } = &handler.kind
            else {
                continue;
            };
            let handler_name = &handler.method.sig.ident;

            for source in source_states {
                if let Some(existing) = seen.insert((source, event.name()), handler_name) {
                    return Err(syn::Error::new_spanned(
                        handler_name,
                        format!(
                            "Duplicate handler for state '{}' and event '{}': '{}' and '{}'",
                            source,
                            event.name(),
                            existing,
                            handler_name
                        ),
                    ));
                }
            }
        }

        Ok(())
    }

    fn to_edges(&self) -> syn::Result<Vec<(&Ident, &Ident)>> {
        let mut edges = Vec::new();
        let mut errors: Option<syn::Error> = None;

        for handler in &self.handlers {
            let HandlerKind::Event {
                dispatch,
                source_states,
                ..
            } = &handler.kind
            else {
                continue;
            };

            for target in dispatch.target_states() {
                if !self.states.contains(target) {
                    let error = syn::Error::new_spanned(target, "Target state not found");
                    match &mut errors {
                        Some(errors) => errors.combine(error),
                        None => errors = Some(error),
                    }
                    continue;
                }

                for source in source_states {
                    if !self.states.contains(source) {
                        let error = syn::Error::new_spanned(source, "Source state not found");
                        match &mut errors {
                            Some(errors) => errors.combine(error),
                            None => errors = Some(error),
                        }
                        continue;
                    }

                    edges.push((source, target));
                }
            }
        }

        match errors {
            Some(error) => Err(error),
            None => Ok(edges),
        }
    }

    fn graph_diagnostic_to_error(&self, diagnostic: GraphDiagnostic) -> syn::Error {
        match diagnostic {
            GraphDiagnostic::UnreachableState { state } => syn::Error::new_spanned(
                &state,
                format!(
                    "State '{}' is unreachable from initial state '{}'",
                    state, self.initial_state
                ),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use syn::parse_str;

    use super::*;
    use crate::attrs::FsmArgs;

    fn fsm_args() -> FsmArgs {
        FsmArgs {
            initial: parse_str("Idle").unwrap(),
            channel_size: 100,
            tracing: false,
            serde: false,
        }
    }

    #[test]
    fn test_valid_fsm_passes_validation() {
        let input: syn::ItemImpl = parse_str(
            r#"
            impl MyFsm {
                type Context = ();
                type Error = ();

                #[on(state = Idle, event = Start, next = Running)]
                async fn on_start(&mut self) {}

                #[on(state = Running, event = Stop, next = Idle)]
                async fn on_stop(&mut self) {}
            }
        "#,
        )
        .unwrap();

        let fsm = FsmStructure::parse(fsm_args(), &input).unwrap();
        assert!(fsm.validate().is_ok());
    }

    #[test]
    fn test_duplicate_handlers_fails_validation() {
        let input: syn::ItemImpl = parse_str(
            r#"
            impl MyFsm {
                type Context = ();
                type Error = ();

                #[on(state = Idle, event = Start, next = Running)]
                async fn on_start(&mut self) {}

                #[on(state = Idle, event = Start, next = Running)]
                async fn on_start_dup(&mut self) {}
            }
        "#,
        )
        .unwrap();

        let result = FsmStructure::parse(fsm_args(), &input);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("Duplicate handler"));
    }

    #[test]
    fn test_all_missing_target_states_are_reported() {
        let input: syn::ItemImpl = parse_str(
            r#"
            impl MyFsm {
                type Context = ();
                type Error = ();

                #[on(state = Idle, event = Start, next = Running)]
                async fn on_start(&mut self) {}

                #[on(state = Idle, event = Stop, next = Stopped)]
                async fn on_stop(&mut self) {}
            }
        "#,
        )
        .unwrap();

        let mut fsm = FsmStructure::parse(fsm_args(), &input).unwrap();
        fsm.states.retain(|state| *state == "Idle");

        let error = fsm.validate().unwrap_err();
        let messages: Vec<String> = error.into_iter().map(|error| error.to_string()).collect();

        assert_eq!(
            messages.len(),
            2,
            "expected one error per missing target: {messages:?}"
        );
        assert!(
            messages
                .iter()
                .all(|message| message.contains("Target state not found"))
        );
    }

    #[test]
    fn test_unreachable_state_fails_validation() {
        let input: syn::ItemImpl = parse_str(
            r#"
            impl MyFsm {
                type Context = ();
                type Error = ();

                #[on(state = Idle, event = Start, next = Running)]
                async fn on_start(&mut self) {}

                #[on(state = Unreachable, event = Stop, next = Idle)]
                async fn on_stop(&mut self) {}
            }
        "#,
        )
        .unwrap();

        let result = FsmStructure::parse(fsm_args(), &input);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("unreachable"));
    }
}
