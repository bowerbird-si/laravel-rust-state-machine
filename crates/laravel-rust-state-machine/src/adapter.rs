//! Laravel registration, diagram command and event delivery.
use crate::{Context, Definition, DumpOptions, Marking, Registry, Store, Workflow};
use laravel::console::{Console, command};
use laravel::container::{Inject, Registrar};
use laravel::foundation::ServiceProvider;
use std::collections::BTreeMap;
/// Named workflows supplied by the application's configuration module.
#[derive(Clone, Default)]
pub struct Config(pub BTreeMap<String, Definition>);
impl Config {
    /// Create a registry for subjects sharing one model type.
    pub fn registry<T: 'static>(&self) -> crate::Result<Registry> {
        let mut r = Registry::default();
        for (name, d) in &self.0 {
            r.add_for::<T>(Workflow::new(name, d.clone())?)
        }
        Ok(r)
    }
}
/// Registers Config and workflow:dump.
pub struct Provider(pub Config);
impl ServiceProvider for Provider {
    fn register(&self, app: &mut Registrar) {
        app.instance(self.0.clone());
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
/// Render a named workflow as diagram source.
#[command("workflow:dump")]
pub async fn dump(
    name: String,
    format: String,
    console: &mut Console,
    config: Inject<Config>,
) -> laravel::Result<()> {
    let d = config
        .0
        .get(&name)
        .ok_or_else(|| laravel::abort_with(404, "Unknown workflow"))?;
    let source = d
        .dump(&format, &Marking::default(), &DumpOptions::default())
        .map_err(|e| laravel::abort_with(400, e.to_string()))?;
    console.line(source);
    Ok(())
}
/// Snapshot delivered by Laravel in dispatch order.
#[derive(Clone, Debug)]
pub struct Notification {
    /// Fully qualified event name.
    pub name: String,
    /// Transition name, absent on initialization.
    pub transition: Option<String>,
    /// Tokens at dispatch time.
    pub marking: Marking,
    /// Listener context.
    pub context: Context,
}
/// Apply using synchronous guards and forward ordered snapshots to Laravel.
pub async fn apply(
    name: &str,
    d: Definition,
    s: &mut dyn Store,
    transition: &str,
    context: Context,
    guard: impl Fn(&str, &mut crate::Event<'_>) -> crate::Result<()> + Send + Sync + 'static,
) -> laravel::Result<Marking> {
    let events = std::sync::Arc::new(std::sync::Mutex::new((Vec::new(), 0usize)));
    let queue = events.clone();
    let w = Workflow::new(name, d)
        .map_err(|e| laravel::abort_with(400, e.to_string()))?
        .listen(move |key, e| {
            guard(key, e)?;
            let mut pending = queue
                .lock()
                .map_err(|_| crate::Error::new("event queue unavailable"))?;
            pending.1 += 1 + e.marking.places().len() + e.context.len();
            if pending.1 > 65536 {
                return Err(crate::Error::new("Laravel event snapshot limit exceeded"));
            }
            pending.0.push(Notification {
                name: key.into(),
                transition: e.transition.map(|t| t.name.clone()),
                marking: e.marking.clone(),
                context: e.context.clone(),
            });
            Ok(())
        });
    let result = w.apply(s, transition, context);
    let list = std::mem::take(
        &mut events
            .lock()
            .map_err(|_| laravel::abort_with(500, "event queue unavailable"))?
            .0,
    );
    for event in list {
        laravel::event::dispatch(event).await?
    }
    result.map_err(|e| laravel::abort_with(422, e.to_string()))
}

/// Binds a model attribute to the workflow store using typed accessors.
pub struct Attribute<T> {
    /// Model owned by the caller.
    pub model: T,
    /// Read the marking from the model.
    pub read: fn(&T) -> crate::Result<Marking>,
    /// Update the model before the application saves it.
    pub write: fn(&mut T, &Marking, &Context) -> crate::Result<()>,
}
impl<T: 'static> Store for Attribute<T> {
    fn load(&self) -> crate::Result<Marking> {
        (self.read)(&self.model)
    }
    fn save(&mut self, m: &Marking, c: &Context) -> crate::Result<()> {
        (self.write)(&mut self.model, m, c)
    }
}
