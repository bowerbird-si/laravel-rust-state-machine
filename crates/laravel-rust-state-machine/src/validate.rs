use super::{Definition, Error, Result, Workflow};
use std::any::Any;
use std::collections::HashSet;
impl Definition {
    /// Check workflow or state machine rules, including single-place stores.
    pub fn validate(&self, name: &str, single: bool, machine: bool) -> Result<()> {
        let mut seen = HashSet::new();
        for t in &self.transitions {
            if machine {
                if t.to.len() != 1 {
                    return Err(Error::new(format!(
                        "A transition in StateMachine can only have one output. But the transition \"{}\" in StateMachine \"{}\" has {} outputs.",
                        t.name,
                        name,
                        t.to.len()
                    )));
                }
                for a in &t.from {
                    if a.weight > 1 {
                        return Err(Error::new(format!(
                            "A transition in StateMachine can only have arc with weight equals to one. But the transition \"{}\" in StateMachine \"{}\" has an arc from \"{}\" to the transition with a weight equals to {}.",
                            t.name, name, a.place, a.weight
                        )));
                    }
                }
                if t.from.len() != 1 {
                    return Err(Error::new(format!(
                        "A transition in StateMachine can only have one input. But the transition \"{}\" in StateMachine \"{}\" has {} inputs.",
                        t.name,
                        name,
                        t.from.len()
                    )));
                }
                for a in &t.to {
                    if a.weight != 1 {
                        return Err(Error::new(format!(
                            "A transition in StateMachine can only have arc with weight equals to one. But the transition \"{}\" in StateMachine \"{}\" has an arc from the transition to \"{}\" with a weight equals to {}.",
                            t.name, name, a.place, a.weight
                        )));
                    }
                }
            }
            for a in &t.from {
                if !seen.insert((&a.place, &t.name)) {
                    if machine {
                        return Err(Error::new(format!(
                            "A transition from a place/state must have an unique name. Multiple transitions named \"{}\" from place/state \"{}\" were found on StateMachine \"{}\".",
                            t.name, a.place, name
                        )));
                    }
                    return Err(Error::new(format!(
                        "All transitions for a place must have an unique name. Multiple transitions named \"{}\" where found for place \"{}\" in workflow \"{}\".",
                        t.name, a.place, name
                    )));
                }
            }
        }
        if machine {
            if self.initial.len() > 1 {
                return Err(Error::new(format!(
                    "The state machine \"{}\" cannot store many places. But the definition has {} initial places. Only one is supported.",
                    name,
                    self.initial.len()
                )));
            }
            return Ok(());
        }
        if !single {
            return Ok(());
        }
        for t in &self.transitions {
            if t.to.len() > 1 {
                return Err(Error::new(format!(
                    "The marking store of workflow \"{}\" cannot store many places. But the transition \"{}\" has too many output ({}). Only one is accepted.",
                    name,
                    t.name,
                    t.to.len()
                )));
            }
            for a in &t.from {
                if a.weight > 1 {
                    return Err(Error::new(format!(
                        "The marking store of workflow \"{}\" cannot store many places. But the transition \"{}\" has an arc from place \"{}\" with a weight of {}.",
                        name, t.name, a.place, a.weight
                    )));
                }
            }
            for a in &t.to {
                if a.weight > 1 {
                    return Err(Error::new(format!(
                        "The marking store of workflow \"{}\" cannot store many places. But the transition \"{}\" has an arc to place \"{}\" with a weight of {}.",
                        name, t.name, a.place, a.weight
                    )));
                }
            }
        }
        if self.initial.len() > 1 {
            return Err(Error::new(format!(
                "The marking store of workflow \"{}\" cannot store many places. But the definition has {} initial places. Only one is supported.",
                name,
                self.initial.len()
            )));
        }
        Ok(())
    }
}
type Strategy = dyn Fn(&Workflow, &dyn Any) -> bool + Send + Sync;
/// Registry of workflows with per-subject support strategies.
#[derive(Default)]
pub struct Registry(Vec<(Workflow, Box<Strategy>)>);
impl Registry {
    /// Register a workflow and predicate.
    pub fn add(&mut self, w: Workflow, f: impl Fn(&Workflow, &dyn Any) -> bool + Send + Sync + 'static) {
        self.0.push((w, Box::new(f)))
    }
    /// Register for one subject type.
    pub fn add_for<T: Any>(&mut self, w: Workflow) {
        self.add(w, |_, s| s.is::<T>())
    }
    fn matches<'a>(&'a self, s: &'a dyn Any, name: Option<&'a str>) -> impl Iterator<Item = &'a Workflow> {
        self.0
            .iter()
            .filter(move |(w, f)| name.is_none_or(|n| n == w.name()) && f(w, s))
            .map(|(w, _)| w)
    }
    /// Check for a match, including ambiguous matches.
    pub fn has(&self, s: &dyn Any, name: Option<&str>) -> bool {
        self.matches(s, name).next().is_some()
    }
    /// All matching workflows.
    pub fn all<'a>(&'a self, s: &'a dyn Any) -> Vec<&'a Workflow> {
        self.matches(s, None).collect()
    }
    /// Resolve a unique workflow.
    pub fn get<'a, T: Any>(&'a self, s: &'a T, name: Option<&'a str>) -> Result<&'a Workflow> {
        let class = std::any::type_name::<T>();
        let ws: Vec<_> = self.matches(s, name).collect();
        match ws.as_slice() {
            [w] => Ok(w),
            [] => Err(Error::new(format!(
                "Unable to find a workflow for class \"{class}\"."
            ))),
            _ => Err(Error::new(format!(
                "Too many workflows ({}) match this subject ({class}); set a different name on each and use the second (name) argument of this method.",
                ws.iter().map(|w| w.name()).collect::<Vec<_>>().join(", ")
            ))),
        }
    }
}
