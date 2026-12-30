# Getting started

This page shows how to add laravel-rust-state-machine to a project and where to go from there.

Add the crate:

```toml
[dependencies]
laravel-rust-state-machine = "0.1"
```

Then follow the quick start in the [README](https://github.com/bowerbird-si/laravel-rust-state-machine#quick-start).

## Laravel

Enable the `laravel` feature and register `adapter::Provider` with a named `adapter::Config` from your application configuration module. Resolve that config and call `registry::<Post>()` for the model type. Implement `Store` on your model by delegating to a `State` or `Marking` field. The command `workflow:dump article mermaid` prints source. Enable `graphviz` for DOT output and `expression` for `Event::guard`. Use `adapter::apply` to deliver notifications to Laravel.

Save the model in the same transaction as the surrounding operation. A failed listener can run after a state has been written. Give guards trusted expressions and expose only the values they need.
