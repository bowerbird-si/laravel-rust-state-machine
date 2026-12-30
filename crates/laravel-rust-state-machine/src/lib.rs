//! Weighted workflows and state machines following Symfony Workflow.
#![forbid(unsafe_code)]
use std::collections::{BTreeMap, HashSet};
use std::fmt;
mod validate;
pub use validate::Registry;
mod dump;
pub use dump::*;
#[cfg(feature = "laravel")]
pub mod adapter;

/// A context value supplied by an application or listener.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Value {
    /// An event flag.
    Bool(bool),
    /// A counter or identifier.
    Int(i64),
    /// A label.
    Text(String),
}
/// Values propagated through a transition.
pub type Context = BTreeMap<String, Value>;
/// Ordered metadata for the workflow, places and transitions.
pub type Metadata = Vec<(String, String)>;
/// Workflow errors retain Symfony's message and transition blockers.
#[derive(Clone, Debug)]
pub struct Error {
    /// Diagnostic for the caller.
    pub message: String,
    /// Reasons a transition could not run.
    pub blockers: Vec<Blocker>,
    /// Context supplied to apply.
    pub context: Context,
}
impl Error {
    /// Creates a store or listener error.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            blockers: vec![],
            context: Context::new(),
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Error {}
/// Result of a workflow operation.
pub type Result<T> = std::result::Result<T, Error>;
/// A weighted connection to a place.
#[derive(Clone, Debug)]
pub struct Arc {
    /// Place name.
    pub place: String,
    /// Tokens consumed or produced.
    pub weight: i64,
}
impl Arc {
    /// Create an arc, for example Arc::new("paid", 2).
    pub fn new(place: impl Into<String>, weight: i64) -> Result<Self> {
        let a = Self {
            place: place.into(),
            weight,
        };
        a.check()?;
        Ok(a)
    }
    fn check(&self) -> Result<()> {
        if self.weight < 1 {
            return Err(Error::new(format!(
                "The weight must be greater than 0, {} given.",
                self.weight
            )));
        }
        if self.place.is_empty() {
            return Err(Error::new("The place name cannot be empty."));
        }
        Ok(())
    }
}
/// A named operation with ordered input and output arcs.
#[derive(Clone, Debug, Default)]
pub struct Transition {
    /// Name used by apply.
    pub name: String,
    /// Input arcs.
    pub from: Vec<Arc>,
    /// Output arcs.
    pub to: Vec<Arc>,
    /// Per-transition labels and attributes.
    pub meta: Metadata,
}
impl Transition {
    /// Create a unit transition from one place to another.
    pub fn new(name: &str, from: &str, to: &str) -> Result<Self> {
        Ok(Self {
            name: name.into(),
            from: vec![Arc::new(from, 1)?],
            to: vec![Arc::new(to, 1)?],
            meta: vec![],
        })
    }
}
/// A net in definition order. Build infers places from arcs.
#[derive(Clone, Debug, Default)]
pub struct Definition {
    /// Declared places.
    pub places: Vec<String>,
    /// Initial tokens, one per entry.
    pub initial: Vec<String>,
    /// Transitions in firing order.
    pub transitions: Vec<Transition>,
    /// Workflow metadata.
    pub meta: Metadata,
    /// Metadata keyed by place.
    pub place_meta: BTreeMap<String, Metadata>,
}
/// The definition doubles as a builder.
pub type DefinitionBuilder = Definition;
impl Definition {
    /// Add a place in declaration order.
    pub fn add_place(mut self, p: impl Into<String>) -> Self {
        self.places.push(p.into());
        self
    }
    /// Append a transition.
    pub fn add_transition(mut self, t: Transition) -> Self {
        self.transitions.push(t);
        self
    }
    /// Set the initial places.
    pub fn set_initial_places(mut self, p: Vec<String>) -> Self {
        self.initial = p;
        self
    }
    /// Remove all definitions and metadata.
    pub fn clear(&mut self) {
        *self = Self::default()
    }
    /// Validate arcs, infer places and select the default initial place.
    pub fn build(mut self) -> Result<Self> {
        if self.places.len() + self.transitions.len() + self.initial.len() > 16384 {
            return Err(Error::new("definition exceeds 16384 entries"));
        }
        self.check_size()?;
        let mut known = HashSet::new();
        self.places.retain(|p| known.insert(p.clone()));
        let mut work = 0;
        for t in &self.transitions {
            if t.from.len() + t.to.len() > 16384 {
                return Err(Error::new("too many arcs"));
            }
            work += t.from.len() + t.to.len() + t.from.len() * t.to.len();
            if work > 65536 {
                return Err(Error::new("definition exceeds 65536 arc operations"));
            }
            for a in t.from.iter().chain(&t.to) {
                a.check()?;
                if known.insert(a.place.clone()) {
                    self.places.push(a.place.clone())
                }
            }
        }
        if self.initial.is_empty() {
            self.initial.extend(self.places.first().cloned())
        }
        for p in &self.initial {
            if !known.contains(p) {
                return Err(Error::new(format!(
                    "Place \"{p}\" cannot be the initial place as it does not exist."
                )));
            }
        }
        Ok(self)
    }
}
/// A token count per place, with insertion order for single-state stores.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marking {
    places: BTreeMap<String, i64>,
    order: Vec<String>,
    /// Context after a successful apply.
    pub context: Context,
}
impl Marking {
    /// Token counts by place.
    pub fn places(&self) -> &BTreeMap<String, i64> {
        &self.places
    }
    /// Count tokens or return zero for an absent place.
    pub fn count(&self, p: &str) -> i64 {
        self.places.get(p).copied().unwrap_or_default()
    }
    /// Whether a place has tokens.
    pub fn has(&self, p: &str) -> bool {
        self.places.contains_key(p)
    }
    fn positive(n: i64) -> Result<()> {
        if n < 1 {
            return Err(Error::new(format!(
                "The number of tokens must be greater than 0, \"{n}\" given."
            )));
        }
        Ok(())
    }
    /// Add positive tokens.
    pub fn mark(&mut self, p: &str, n: i64) -> Result<()> {
        Self::positive(n)?;
        let v = self
            .count(p)
            .checked_add(n)
            .ok_or_else(|| Error::new("token count overflow"))?;
        if !self.has(p) {
            self.order.push(p.into())
        }
        self.places.insert(p.into(), v);
        Ok(())
    }
    /// Consume tokens and remove an empty place.
    pub fn unmark(&mut self, p: &str, n: i64) -> Result<()> {
        Self::positive(n)?;
        let v = self.count(p);
        if v == 0 {
            return Err(Error::new(format!("The place \"{p}\" is not marked.")));
        }
        if v < n {
            return Err(Error::new(format!(
                "The place \"{p}\" could not contain a negative token number: \"{v}\" (initial) - \"{n}\" (nbToken) = \"{}\".",
                v - n
            )));
        }
        if n == v {
            self.places.remove(p);
            self.order.retain(|k| k != p)
        } else {
            self.places.insert(p.into(), v - n);
        }
        Ok(())
    }
}
/// Subject-backed marking store. Implement on a model to map an attribute.
pub trait Store: std::any::Any {
    /// Read the model.
    fn load(&self) -> Result<Marking>;
    /// Persist the new marking.
    fn save(&mut self, m: &Marking, c: &Context) -> Result<()>;
}
impl Store for Marking {
    fn load(&self) -> Result<Marking> {
        Ok(self.clone())
    }
    fn save(&mut self, m: &Marking, c: &Context) -> Result<()> {
        self.clone_from(m);
        self.context.clone_from(c);
        Ok(())
    }
}
/// A single-state attribute.
#[derive(Default, Debug)]
pub struct State(pub Option<String>);
impl Store for State {
    fn load(&self) -> Result<Marking> {
        let mut m = Marking::default();
        if let Some(p) = &self.0 {
            m.mark(p, 1)?
        }
        Ok(m)
    }
    fn save(&mut self, m: &Marking, _: &Context) -> Result<()> {
        self.0 = m.order.first().cloned();
        Ok(())
    }
}
/// Missing tokens.
pub const BLOCKED_BY_MARKING: &str = "19beefc8-6b1e-4716-9d07-a39bd6d16e34";
/// Guard expression evaluated to false.
pub const BLOCKED_BY_EXPRESSION: &str = "326a1e9c-0c12-11e8-ba89-0ed5f89f718b";
/// Listener blocked the transition.
pub const UNKNOWN: &str = "e8b5bbb9-5913-4b98-bfa6-65dbd228a82a";
/// A reason to refuse a transition.
#[derive(Clone, Debug)]
pub struct Blocker {
    /// Stable Symfony code.
    pub code: String,
    /// Human-readable reason.
    pub message: String,
    /// Optional expression or custom details.
    pub parameters: Context,
    /// Marking when blocked for lack of tokens.
    pub marking: Option<Marking>,
}
/// A synchronous event shared across all three name levels.
pub struct Event<'a> {
    /// Subject whose marking is being checked or changed.
    pub subject: &'a mut dyn Store,
    /// Current marking.
    pub marking: &'a Marking,
    /// None for the initial entered event.
    pub transition: Option<&'a Transition>,
    /// The workflow raising this event.
    pub workflow: &'a Workflow,
    /// Context, mutable during transition.
    pub context: Context,
    /// Guard blockers in listener order.
    pub blockers: Vec<Blocker>,
}
impl Event<'_> {
    /// Read a typed model in a synchronous guard.
    pub fn subject<T: std::any::Any>(&self) -> Option<&T> {
        let value: &dyn std::any::Any = &*self.subject;
        value.downcast_ref()
    }
    /// Add an unknown blocker or clear all blockers.
    pub fn set_blocked(&mut self, blocked: bool, message: Option<&str>) {
        if !blocked {
            self.blockers.clear();
            return;
        }
        self.blockers.push(Blocker {
            code: UNKNOWN.into(),
            message: message
                .unwrap_or("The transition has been blocked by a guard.")
                .into(),
            parameters: Context::new(),
            marking: None,
        })
    }
    /// Evaluate an expression using the application's subject variables.
    #[cfg(feature = "expression")]
    pub fn guard(
        &mut self,
        source: &str,
        vars: &laravel_rust_expression_language_core::Variables,
    ) -> Result<()> {
        let value = laravel_rust_expression_language_core::ExpressionLanguage::new()
            .evaluate(source, vars)
            .map_err(|e| Error::new(e.to_string()))?;
        if !value.is_truthy() {
            self.blockers.push(Blocker {
                code: BLOCKED_BY_EXPRESSION.into(),
                message: "The expression blocks the transition.".into(),
                parameters: Context::from([("expression".into(), Value::Text(source.into()))]),
                marking: None,
            })
        }
        Ok(())
    }
}
type Listener = dyn Fn(&str, &mut Event<'_>) -> Result<()> + Send + Sync;
/// A reusable workflow over an application-provided store.
pub struct Workflow {
    definition: Definition,
    name: String,
    listener: Option<Box<Listener>>,
    events: Option<Vec<String>>,
    known: HashSet<String>,
}
/// A workflow used with a single-state store.
pub type StateMachine = Workflow;
impl Workflow {
    /// Build a named workflow.
    pub fn new(name: &str, d: Definition) -> Result<Self> {
        let definition = d.build()?;
        let known = definition.places.iter().cloned().collect();
        Ok(Self {
            definition,
            name: if name.is_empty() { "unnamed" } else { name }.into(),
            listener: None,
            events: None,
            known,
        })
    }
    /// Build and validate a single-state workflow.
    pub fn state_machine(name: &str, d: Definition) -> Result<Self> {
        let w = Self::new(name, d)?;
        w.definition.validate(w.name(), true, true)?;
        Ok(w)
    }
    /// Workflow name.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// Access the normalized definition.
    pub fn definition(&self) -> &Definition {
        &self.definition
    }
    /// Register a dispatcher for all event names.
    pub fn listen(mut self, f: impl Fn(&str, &mut Event<'_>) -> Result<()> + Send + Sync + 'static) -> Self {
        self.listener = Some(Box::new(f));
        self
    }
    /// Configure an allow-list or a list of names prefixed with !.
    pub fn events(mut self, v: Vec<String>) -> Result<Self> {
        if v.iter().any(|k| k.starts_with('!')) && v.iter().any(|k| !k.starts_with('!')) {
            return Err(Error::new(format!(
                "Cannot mix allow-list and block-list entries in $eventsToDispatch for workflow \"{}\": every entry must start with \"!\" (block-list mode) or none of them must (allow-list mode).",
                self.name
            )));
        }
        if v.iter().any(|k| k == "!workflow.guard") {
            return Err(Error::new(format!(
                "The \"workflow.guard\" event cannot be disabled in $eventsToDispatch for workflow \"{}\": it is always dispatched.",
                self.name
            )));
        }
        self.events = Some(v);
        Ok(self)
    }
    fn emit<'a>(
        &'a self,
        kind: &str,
        s: &'a mut dyn Store,
        m: &'a Marking,
        t: Option<&'a Transition>,
        c: &Context,
    ) -> Result<Event<'a>> {
        let mut e = Event {
            subject: s,
            workflow: self,
            marking: m,
            transition: t,
            context: c.clone(),
            blockers: vec![],
        };
        let Some(f) = &self.listener else { return Ok(e) };
        let key = format!("workflow.{kind}");
        if kind != "guard" {
            if c.get(&format!("workflow_disable_{kind}_event")) == Some(&Value::Bool(true)) {
                return Ok(e);
            }
            if let Some(v) = &self.events {
                let block = v.first().is_some_and(|k| k.starts_with('!'));
                if if block {
                    v.contains(&format!("!{key}"))
                } else {
                    !v.contains(&key)
                } {
                    return Ok(e);
                }
            }
        }
        let prefix = format!("workflow.{}.{kind}", self.name);
        f(&key, &mut e)?;
        f(&prefix, &mut e)?;
        let send = |n: &str, event: &mut Event<'_>| f(&format!("{prefix}.{n}"), event);
        match t {
            None => {
                for p in &self.definition.initial {
                    send(p, &mut e)?
                }
            }
            Some(t) if matches!(kind, "leave" | "enter" | "entered") => {
                for a in if kind == "leave" { &t.from } else { &t.to } {
                    send(&a.place, &mut e)?
                }
            }
            Some(_) if kind == "announce" => {
                for next in self.get_enabled_transitions(e.subject)? {
                    send(&next.name, &mut e)?
                }
            }
            Some(t) => send(&t.name, &mut e)?,
        }
        Ok(e)
    }
    /// Initialize an empty subject and validate the stored places.
    pub fn get_marking(&self, s: &mut dyn Store, c: &Context) -> Result<Marking> {
        let mut m = s.load()?;
        if m.places.is_empty() {
            if self.definition.initial.is_empty() {
                return Err(Error::new(format!(
                    "The Marking is empty and there is no initial place for workflow \"{}\".",
                    self.name
                )));
            }
            for p in &self.definition.initial {
                m.mark(p, 1)?
            }
            s.save(&m, &Context::new())?;
            let initial = Context::from([("initial".into(), Value::Bool(true))]);
            self.emit("entered", s, &m, None, if c.is_empty() { &initial } else { c })?;
        }
        for p in &m.order {
            if !self.known.contains(p) {
                let extra = if self.known.is_empty() {
                    " It seems you forgot to add places to the current workflow."
                } else {
                    ""
                };
                return Err(Error::new(format!(
                    "Place \"{p}\" is not valid for workflow \"{}\".{extra}",
                    self.name
                )));
            }
        }
        Ok(m)
    }
    fn check(&self, s: &mut dyn Store, m: &Marking, t: &Transition) -> Result<Vec<Blocker>> {
        if t.from.iter().any(|a| m.count(&a.place) < a.weight) {
            return Ok(vec![Blocker {
                code: BLOCKED_BY_MARKING.into(),
                message: "The marking does not enable the transition.".into(),
                parameters: Context::new(),
                marking: None,
            }]);
        }
        Ok(self.emit("guard", s, m, Some(t), &Context::new())?.blockers)
    }
    /// Return all enabled transitions in definition order.
    pub fn get_enabled_transitions(&self, s: &mut dyn Store) -> Result<Vec<&Transition>> {
        let m = self.get_marking(s, &Context::new())?;
        let mut out = vec![];
        for t in &self.definition.transitions {
            if self.check(s, &m, t)?.is_empty() {
                out.push(t)
            }
        }
        Ok(out)
    }
    /// Find the first enabled match.
    pub fn get_enabled_transition(&self, s: &mut dyn Store, name: &str) -> Result<Option<&Transition>> {
        let m = self.get_marking(s, &Context::new())?;
        for t in &self.definition.transitions {
            if t.name == name && self.check(s, &m, t)?.is_empty() {
                return Ok(Some(t));
            }
        }
        Ok(None)
    }
    /// Determine whether the subject can fire this transition.
    pub fn can(&self, s: &mut dyn Store, name: &str) -> Result<bool> {
        Ok(self.get_enabled_transition(s, name)?.is_some())
    }
    fn failure(&self, name: &str, blockers: Vec<Blocker>, context: Context) -> Error {
        let message = if blockers.is_empty() {
            format!(
                "Transition \"{name}\" is not defined for workflow \"{}\".",
                self.name
            )
        } else {
            format!(
                "Cannot apply transition \"{name}\" on workflow \"{}\".",
                self.name
            )
        };
        Error {
            message,
            blockers,
            context,
        }
    }
    /// Return guard reasons before marking failures.
    pub fn build_transition_blocker_list(&self, s: &mut dyn Store, name: &str) -> Result<Vec<Blocker>> {
        let m = self.get_marking(s, &Context::new())?;
        let mut best = vec![];
        for t in self.definition.transitions.iter().filter(|t| t.name == name) {
            best = self.check(s, &m, t)?;
            if !best.iter().any(|b| b.code == BLOCKED_BY_MARKING) {
                return Ok(best);
            }
        }
        if best.is_empty() {
            return Err(self.failure(name, best, Context::new()));
        }
        attach_marking(&mut best, &m);
        Ok(best)
    }
    /// Apply all approved transitions, persisting each before entered and announce.
    pub fn apply(&self, s: &mut dyn Store, name: &str, mut c: Context) -> Result<Marking> {
        let mut m = self.get_marking(s, &c)?;
        let mut approved = vec![];
        let mut best = vec![];
        for t in self.definition.transitions.iter().filter(|t| t.name == name) {
            let b = self.check(s, &m, t)?;
            if b.is_empty() {
                approved.push(t)
            } else if best.is_empty() || !b.iter().any(|v| v.code == BLOCKED_BY_MARKING) {
                best = b
            }
        }
        if approved.is_empty() {
            attach_marking(&mut best, &m);
            return Err(self.failure(name, best, c));
        }
        let scan = self.definition.transitions.len() + self.definition.places.len();
        if approved.len().saturating_mul(scan) > 1_000_000 {
            return Err(Error::new("transition exceeds workflow work limit"));
        }
        for t in approved {
            self.emit("leave", s, &m, Some(t), &c)?;
            for a in &t.from {
                m.unmark(&a.place, a.weight)?
            }
            c = self.emit("transition", s, &m, Some(t), &c)?.context;
            self.emit("enter", s, &m, Some(t), &c)?;
            for a in &t.to {
                m.mark(&a.place, a.weight)?
            }
            s.save(&m, &c)?;
            for k in ["entered", "completed", "announce"] {
                self.emit(k, s, &m, Some(t), &c)?;
            }
        }
        m.context = c;
        Ok(m)
    }
}
/// Build a global, workflow or detail event name.
pub fn event_name(kind: &str, workflow: Option<&str>, detail: Option<&str>) -> Result<String> {
    match (workflow, detail) {
        (None, Some(_)) => Err(Error::new("Missing workflow name.")),
        (None, None) => Ok(format!("workflow.{kind}")),
        (Some(w), None) => Ok(format!("workflow.{w}.{kind}")),
        (Some(w), Some(p)) => Ok(format!("workflow.{w}.{kind}.{p}")),
    }
}
impl Event<'_> {
    /// Format AuditTrailListener records for a global event.
    pub fn audit(&self, name: &str, class: &str) -> Vec<String> {
        let Some(t) = self.transition else { return vec![] };
        let record = |verb: &str, value: &str| {
            format!(
                "{verb} \"{value}\" for subject of class \"{class}\" in workflow \"{}\".",
                self.workflow.name()
            )
        };
        match name {
            "workflow.leave" => t.from.iter().map(|a| record("Leaving", &a.place)).collect(),
            "workflow.enter" => t.to.iter().map(|a| record("Entering", &a.place)).collect(),
            "workflow.transition" => vec![record("Transition", &t.name)],
            _ => vec![],
        }
    }
}

impl Definition {
    fn check_size(&self) -> Result<()> {
        let error = || Error::new("definition exceeds text budget");
        let mut remaining = 8usize << 20;
        let mut charge = |s: &str, n: usize| -> Result<()> {
            if s.len() > 65536 {
                return Err(error());
            }
            remaining = remaining
                .checked_sub(s.len().saturating_mul(n))
                .ok_or_else(error)?;
            Ok(())
        };
        if self.place_meta.len() > 16384 {
            return Err(error());
        }
        for p in self
            .places
            .iter()
            .chain(&self.initial)
            .chain(self.place_meta.keys())
        {
            charge(p, 1)?
        }
        for m in self.place_meta.values().chain(std::iter::once(&self.meta)) {
            if m.len() > 4096 {
                return Err(error());
            }
            for (k, v) in m {
                charge(k, 1)?;
                charge(v, 1)?
            }
        }
        for t in &self.transitions {
            if t.from.len() + t.to.len() > 16384 || t.meta.len() > 4096 {
                return Err(error());
            }
            let n = 1 + t.from.len() * t.to.len();
            charge(&t.name, n)?;
            for (k, v) in &t.meta {
                charge(k, n)?;
                charge(v, n)?
            }
            for a in &t.from {
                charge(&a.place, 1 + t.to.len())?
            }
            for a in &t.to {
                charge(&a.place, 1 + t.from.len())?
            }
        }
        Ok(())
    }
}

fn attach_marking(blockers: &mut [Blocker], m: &Marking) {
    if let Some(b) = blockers.first_mut().filter(|b| b.code == BLOCKED_BY_MARKING) {
        b.marking = Some(m.clone())
    }
}
