# Migrating from PHP

| Symfony | Rust |
| --- | --- |
| `DefinitionBuilder` | `DefinitionBuilder` |
| `MethodMarkingStore` | `State / Marking` |
| `Workflow::can` | `can` |
| `Workflow::apply` | `apply` |
| `getEnabledTransitions` | `get_enabled_transitions` |
| `getEnabledTransition` | `get_enabled_transition` |
| `buildTransitionBlockerList` | `build_transition_blocker_list` |
| `Registry::get` | `Registry::get` |
| `DumperInterface::dump` | `Definition::dump` |

## Differences from PHP

- `bundle` — Symfony service discovery, bundle attributes and console registration require its container. Use the Laravel adapter and explicit stores.
- `debug` — The Symfony profiler and trace collector require its debug container. Use event listeners for tracing.
- `security` — Security token, authorization and validator functions require Symfony services. Supply application variables and guards.
- `native` — Metadata uses ordered string pairs. Stores use typed attributes instead of PHP reflection. Guard messages omit PHP caller names.
- `limits` — Definitions have finite size and arc work limits. Token counts use checked signed 64-bit arithmetic.
- `delivery` — Laravel receives event snapshots after execution. Register synchronous guards on the workflow to block a transition.
