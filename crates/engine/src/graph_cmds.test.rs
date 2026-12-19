#[cfg(test)]
mod delete_tests {
    use crate::{execute, sample_session};
    use serde_json::json;

    /// Deleting a graph that sits before the open one must not switch the user to another graph.
    #[test]
    fn deleting_an_earlier_graph_keeps_the_open_graph_open() {
        let mut s = sample_session();
        let run = |s: &mut crate::Session, id: &str, p: serde_json::Value| execute(s, id, &p).unwrap_or_else(|e| panic!("{id}: {e}"));
        run(&mut s, "file.new", json!({"template": "empty", "name": "Mine"}));
        for _ in 0..3 {
            run(&mut s, "graph.duplicate", json!({}));
        }
        let count = s.pkg.graphs.len();
        assert!(count >= 4, "need four graphs, got {count}");
        run(&mut s, "graph.open", json!({"graph": 2}));
        let open_name = s.pkg.graphs[s.graph].name.clone();
        run(&mut s, "graph.delete", json!({"graph": 0}));
        assert_eq!(s.pkg.graphs.len(), count - 1);
        assert_eq!(s.pkg.graphs[s.graph].name, open_name, "the open graph changed");
    }

    /// Setting the same input id on another graph must not continue the previous undo entry.
    #[test]
    fn exposed_set_does_not_merge_across_graphs() {
        let mut s = sample_session();
        let run = |s: &mut crate::Session, id: &str, p: serde_json::Value| execute(s, id, &p).unwrap_or_else(|e| panic!("{id}: {e}"));
        run(&mut s, "file.new", json!({"template": "empty", "name": "Mine"}));
        run(&mut s, "graph.exposed.add", json!({"id": "amount", "default": 0.0}));
        let first = s.graph;
        run(&mut s, "graph.duplicate", json!({}));
        let second = s.graph;
        run(&mut s, "graph.open", json!({"graph": first}));
        let input = |s: &crate::Session, graph: usize| s.pkg.graphs[graph].inputs.get("amount").cloned();
        let before_first = input(&s, first);
        let before_second = input(&s, second);
        let base = s.history().len();
        run(&mut s, "graph.exposed.set", json!({"id": "amount", "value": 0.25}));
        run(&mut s, "graph.open", json!({"graph": second}));
        run(&mut s, "graph.exposed.set", json!({"id": "amount", "value": 0.75}));
        assert_eq!(s.history().len(), base + 2, "setting the same input on another graph merged into the previous undo entry");
        let edited_first = input(&s, first);
        assert_ne!(edited_first, before_first);
        assert_ne!(input(&s, second), before_second);
        run(&mut s, "edit.undo", json!({}));
        assert_eq!(input(&s, first), edited_first, "undo in the second graph rewrote the first");
        assert_eq!(input(&s, second), before_second);
        run(&mut s, "edit.undo", json!({}));
        assert_eq!(input(&s, first), before_first);
        assert_eq!(input(&s, second), before_second);
    }
}
