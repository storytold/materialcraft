use materialcraft_engine::{EngineError, commands, execute, new_session};
use serde_json::json;

fn refused(result: materialcraft_engine::Result<serde_json::Value>, reason: &str) -> bool {
    matches!(result, Err(EngineError::Disabled { why, .. }) if why == reason)
}

/// A host that makes the session read-only for a reason gets that reason back from every command that would change a package or write a
/// file, while looking, navigating and selecting go on; turning it off gives everything back.
#[test]
fn a_read_only_session_refuses_what_changes_a_package_and_lets_the_rest_through() {
    let mut session = new_session();
    let node = execute(&mut session, "graph.node.add", &json!({"def": "uniform", "at": [10, 10]})).unwrap()["id"].as_u64().unwrap();
    let before = session.pkg.clone();

    session.set_read_only(Some("the licence has expired".into()));
    assert_eq!(session.read_only(), Some("the licence has expired"));
    let reason = "the licence has expired";
    assert!(refused(execute(&mut session, "graph.node.add", &json!({"def": "uniform", "at": [90, 90]})), reason));
    assert!(refused(execute(&mut session, "graph.node.param", &json!({"id": node, "param": "color", "value": [1.0, 0.0, 0.0, 1.0]})), reason));
    assert!(refused(execute(&mut session, "edit.undo", &json!({})), reason), "undo is a change too");
    assert!(refused(execute(&mut session, "edit.delete", &json!({"ids": [node]})), reason), "so is a command that selection_commands runs");
    assert!(refused(execute(&mut session, "file.save", &json!({"path": "never-written.sbs"})), reason));
    assert!(refused(execute(&mut session, "file.export", &json!({"path": "never-written.png"})), reason));
    assert_eq!(session.pkg, before, "nothing changed");

    for id in ["session.inspect", "library.tree", "graph.cook", "graph.templates", "edit.selectAll", "edit.selectNone"] {
        assert!(!matches!(execute(&mut session, id, &json!({})), Err(EngineError::Disabled { .. })), "{id} stays available");
    }
    execute(&mut session, "graph.select", &json!({"ids": [node]})).expect("selecting stays available");

    let listed = commands::list(&session, Some("graph.node.add"));
    assert_eq!(listed[0]["enabled"], json!(false), "a command listing says what is refused");
    assert_eq!(commands::list(&session, Some("session.inspect"))[0]["enabled"], json!(true));

    session.set_read_only(None);
    assert_eq!(session.read_only(), None);
    execute(&mut session, "graph.node.add", &json!({"def": "uniform", "at": [90, 90]})).expect("writable again");
}

/// Turned on with a change made before, the session keeps it and its undo history; turned off, the change is undoable again.
#[test]
fn a_read_only_session_keeps_the_changes_made_before_it_and_their_history() {
    let mut session = new_session();
    execute(&mut session, "graph.node.add", &json!({"def": "uniform", "at": [10, 10]})).unwrap();
    let changed = session.pkg.clone();

    session.set_read_only(Some("held by another session".into()));
    assert!(refused(execute(&mut session, "edit.undo", &json!({})), "held by another session"));
    assert_eq!(session.pkg, changed, "the earlier change is kept");
    assert!(session.modified, "and it is still unsaved");

    session.set_read_only(Some("   ".into()));
    assert_eq!(session.read_only(), None, "an empty reason is off");
    execute(&mut session, "edit.undo", &json!({})).expect("undoable again");
    assert_ne!(session.pkg, changed);
}
