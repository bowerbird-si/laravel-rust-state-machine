//! Builder, registry and event API checks.
use laravel_rust_state_machine::*;
#[test]
fn builder() -> Result<()> {
    let mut b = DefinitionBuilder::default()
        .add_place("a")
        .add_place("a")
        .add_transition(Transition::new("go", "a", "b")?)
        .build()?;
    assert_eq!(b.places, ["a", "b"]);
    assert_eq!(b.initial, ["a"]);
    b.clear();
    assert!(b.places.is_empty());
    assert!(b.set_initial_places(vec!["gone".into()]).build().is_err());
    assert!(Arc::new("", 1).is_err());
    assert!(Arc::new("a", 0).is_err());
    let a = Arc::new("a", 1)?;
    let t = Transition {
        name: "go".into(),
        from: vec![a.clone(); 257],
        to: vec![a; 257],
        meta: vec![],
    };
    assert!(Definition::default().add_transition(t).build().is_err());
    Ok(())
}
#[test]
fn marking() -> Result<()> {
    let mut m = Marking::default();
    assert!(m.unmark("a", 1).is_err());
    assert!(m.mark("a", 0).is_err());
    m.mark("a", i64::MAX)?;
    assert!(m.mark("a", 1).is_err());
    m.unmark("a", i64::MAX)?;
    assert!(!m.has("a"));
    Ok(())
}
#[test]
fn registry() -> Result<()> {
    let mut r = Registry::default();
    let s = State::default();
    r.add_for::<State>(Workflow::new("one", Definition::default())?);
    assert!(r.has(&s, None));
    assert!(r.all(&42).is_empty());
    assert_eq!(r.get(&s, Some("one"))?.name(), "one");
    r.add_for::<State>(Workflow::new("two", Definition::default())?);
    assert!(r.get(&s, None).is_err());
    Ok(())
}
#[test]
fn guards() -> Result<()> {
    let d = Definition::default()
        .add_transition(Transition::new("go", "a", "b")?)
        .add_transition(Transition::new("go", "b", "a")?);
    assert!(
        Workflow::new("net", d.clone())?
            .events(vec!["!workflow.guard".into()])
            .is_err()
    );
    assert!(event_name("guard", None, Some("go")).is_err());
    let w = Workflow::new("net", d)?.events(vec![])?.listen(|n, e| {
        if n == "workflow.guard" {
            e.set_blocked(true, Some("stop"))
        }
        Ok(())
    });
    let mut s = State::default();
    assert!(!w.can(&mut s, "go")?);
    assert!(w.get_enabled_transition(&mut s, "go")?.is_none());
    assert_eq!(w.build_transition_blocker_list(&mut s, "go")?[0].code, UNKNOWN);
    Ok(())
}
#[test]
fn audit() -> Result<()> {
    let d = Definition::default().add_transition(Transition::new("go", "a", "b")?);
    let w = Workflow::new("net", d)?.listen(|n, e| {
        if n == "workflow.transition" {
            assert_eq!(
                e.audit(n, "Post"),
                ["Transition \"go\" for subject of class \"Post\" in workflow \"net\"."]
            )
        }
        Ok(())
    });
    w.apply(&mut State::default(), "go", Context::new())?;
    Ok(())
}
#[test]
#[cfg(feature = "expression")]
fn expression() -> Result<()> {
    let d = Definition::default().add_transition(Transition::new("go", "a", "b")?);
    let w = Workflow::new("net", d)?.listen(|n, e| {
        if n == "workflow.guard" {
            e.guard("3 >= 4", &Default::default())?
        }
        Ok(())
    });
    assert_eq!(
        w.build_transition_blocker_list(&mut State::default(), "go")?[0].code,
        BLOCKED_BY_EXPRESSION
    );
    Ok(())
}

#[test]
#[cfg(feature = "laravel")]
fn model_attribute() -> Result<()> {
    use laravel_rust_state_machine::adapter::{Attribute, Config};
    let d = Definition::default().add_transition(Transition::new("go", "a", "b")?);
    let config = Config(std::collections::BTreeMap::from([("post".into(), d)]));
    let registry = config.registry::<State>()?;
    let mut post = Attribute {
        model: State::default(),
        read: State::load,
        write: State::save,
    };
    registry
        .get(&State::default(), Some("post"))?
        .apply(&mut post, "go", Context::new())?;
    assert_eq!(post.model.0.as_deref(), Some("b"));
    Ok(())
}

#[test]
fn ordered_fan_out() -> Result<()> {
    for n in [256, 512, 1024] {
        let mut d = Definition::default();
        for i in 0..n {
            d.transitions.push(Transition::new(&format!("go{i}"), "a", "b")?);
        }
        let w = Workflow::new("choice", d)?;
        assert_eq!(w.get_enabled_transitions(&mut State::default())?.len(), n);
    }
    assert!(
        Definition::default()
            .add_place("a".repeat(65537))
            .build()
            .is_err()
    );
    Ok(())
}
