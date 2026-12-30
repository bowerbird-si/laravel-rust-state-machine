# Workflow reference

The first declared place is the default initial place. A transition also declares its input and output places. Each initial entry contributes one token. A transition consumes the weight of each input arc and produces the weight of each output arc.

Call the definition validator separately when loading configuration. A state machine requires one input and one output of weight one. A workflow may need multiple inputs. Transitions sharing a name are checked against the same original marking, then fired in declaration order.

## Events

The initial read saves the initial marking and emits entered. A successful apply dispatches guard, leave, transition, enter, entered, completed and announce. Announce checks enabled transitions again and can run guards. Each event reaches its global name, the workflow name and its place or transition name. For example, listen for `workflow.article.entered.live` to observe publication.

Use an empty event list for guards only. Prefix every excluded name with `!` for a block-list. Set `workflow_disable_announce_event` in the context to skip announcements for one call.

## Diagrams and limits

Select `graphviz`, `stategraph`, `mermaid` or `plantuml`. Metadata keys include `label`, `description`, `bg_color`, `color` and `arrow_color`. Treat diagram source as trusted application content when invoking a renderer.

A definition accepts up to 16,384 declared places, initial entries and transitions combined. The sum of input counts, output counts and their products across transitions cannot exceed 65,536. Use positive weights and keep token counts within signed 64-bit range.

Definition text is limited to 64 KiB per string and 8 MiB overall, counting repeated arc labels in diagrams. Each metadata list accepts up to 4,096 pairs.

The number of approved transitions times the combined number of places and transitions may not exceed one million per apply.

The Laravel notification queue accepts 65,536 entries per operation, counting each event, marked place and context item.
