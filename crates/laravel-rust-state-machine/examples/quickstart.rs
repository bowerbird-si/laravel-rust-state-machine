//! Approve a draft.
use laravel_rust_state_machine::{Context, Definition, State, Transition, Workflow};

fn main() -> laravel_rust_state_machine::Result<()> {
    let net = Definition::default().add_transition(Transition::new("approve", "draft", "live")?);
    let workflow = Workflow::new("article", net)?;
    let mut article = State::default();
    workflow.apply(&mut article, "approve", Context::new())?;
    assert_eq!(article.0.as_deref(), Some("live"));
    Ok(())
}
