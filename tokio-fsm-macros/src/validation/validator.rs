use std::collections::{HashMap, HashSet};

use syn::Ident;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GraphDiagnostic {
    UnreachableState { state: Ident },
}

/// Build a forward adjacency list from the edge set.
fn build_adjacency<'a>(edges: &[(&'a Ident, &'a Ident)]) -> HashMap<&'a Ident, Vec<&'a Ident>> {
    let mut adj: HashMap<&Ident, Vec<&Ident>> = HashMap::new();
    for &(source, target) in edges {
        adj.entry(source).or_default().push(target);
    }
    adj
}

/// Compute the set of states reachable from `initial` via the given adjacency
/// list.
fn reachable_from<'a>(
    initial: &'a Ident,
    adj: &HashMap<&'a Ident, Vec<&'a Ident>>,
) -> HashSet<&'a Ident> {
    let mut reachable = HashSet::new();
    let mut stack = vec![initial];

    while let Some(state) = stack.pop() {
        if !reachable.insert(state) {
            continue;
        }
        if let Some(targets) = adj.get(state) {
            for target in targets {
                stack.push(target);
            }
        }
    }

    reachable
}

/// Validate a state machine graph for reachability.
///
/// Returns a list of `GraphDiagnostic` warnings or errors.
pub(crate) fn validate_graph(
    initial: &Ident,
    states: &[Ident],
    edges: &[(&Ident, &Ident)],
) -> Vec<GraphDiagnostic> {
    let mut diagnostics = Vec::new();
    let adj = build_adjacency(edges);
    let reachable = reachable_from(initial, &adj);

    for state in states {
        if !reachable.contains(state) {
            diagnostics.push(GraphDiagnostic::UnreachableState {
                state: state.clone(),
            });
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use proc_macro2::Span;
    use syn::Ident;

    use super::*;

    const WEBSOCKET_EDGES: &[(&str, &str)] = &[
        ("Disconnected", "Connecting"),
        ("Connecting", "Authenticating"),
        ("Connecting", "Backoff"),
        ("Authenticating", "Subscribing"),
        ("Authenticating", "Backoff"),
        ("Subscribing", "Live"),
        ("Subscribing", "Backoff"),
        ("Live", "Degraded"),
        ("Live", "Reconnecting"),
        ("Live", "Closing"),
        ("Degraded", "Live"),
        ("Degraded", "Reconnecting"),
        ("Reconnecting", "Connecting"),
        ("Reconnecting", "Backoff"),
        ("Backoff", "Connecting"),
        ("Backoff", "Closing"),
        ("Closing", "Closed"),
    ];

    fn ident(name: &str) -> Ident {
        Ident::new(name, Span::call_site())
    }

    fn websocket_states() -> Vec<Ident> {
        [
            "Disconnected",
            "Connecting",
            "Authenticating",
            "Subscribing",
            "Live",
            "Degraded",
            "Reconnecting",
            "Backoff",
            "Closing",
            "Closed",
        ]
        .into_iter()
        .map(ident)
        .collect()
    }

    fn owned_edges(edges: &[(&str, &str)]) -> Vec<(Ident, Ident)> {
        edges.iter().map(|(s, t)| (ident(s), ident(t))).collect()
    }

    fn edge_refs(edges: &[(Ident, Ident)]) -> Vec<(&Ident, &Ident)> {
        edges.iter().map(|(s, t)| (s, t)).collect()
    }

    #[test]
    fn canonical_websocket_graph_has_no_diagnostics() {
        let states = websocket_states();
        let edges = owned_edges(WEBSOCKET_EDGES);

        let diags = validate_graph(&ident("Disconnected"), &states, &edge_refs(&edges));
        assert!(diags.is_empty());
    }

    #[derive(Clone, Debug)]
    struct WebSocketSubgraph {
        mask: u32,
    }

    impl quickcheck::Arbitrary for WebSocketSubgraph {
        fn arbitrary(g: &mut quickcheck::Gen) -> Self {
            let mask = u32::arbitrary(g) & ((1 << WEBSOCKET_EDGES.len()) - 1);
            WebSocketSubgraph { mask }
        }
    }

    quickcheck::quickcheck! {
        fn prop_graph_validation_matches_reference_implementation(subgraph: WebSocketSubgraph) -> bool {
            let active_edges: Vec<(Ident, Ident)> = WEBSOCKET_EDGES
                .iter()
                .enumerate()
                .filter(|(idx, _)| (subgraph.mask & (1 << idx)) != 0)
                .map(|(_, &(s, t))| (ident(s), ident(t)))
                .collect();

            let states = websocket_states();
            let initial = ident("Disconnected");

            let diags = validate_graph(&initial, &states, &edge_refs(&active_edges));

            // Reference BFS over plain names, independent of the Ident-keyed validator.
            let active_edge_names: Vec<(&str, &str)> = WEBSOCKET_EDGES
                .iter()
                .enumerate()
                .filter(|(idx, _)| (subgraph.mask & (1 << idx)) != 0)
                .map(|(_, &edge)| edge)
                .collect();

            let mut ref_reachable = std::collections::HashSet::new();
            let mut stack = vec!["Disconnected"];
            while let Some(curr) = stack.pop() {
                if ref_reachable.insert(curr) {
                    for &(src, tgt) in &active_edge_names {
                        if src == curr {
                            stack.push(tgt);
                        }
                    }
                }
            }

            for state in &states {
                let state_name = state.to_string();
                let is_unreachable = !ref_reachable.contains(state_name.as_str());
                let reported_unreachable = diags.iter().any(|d| match d {
                    GraphDiagnostic::UnreachableState { state: s } => s == state,
                });
                if is_unreachable != reported_unreachable {
                    return false;
                }
            }

            true
        }
    }
}
