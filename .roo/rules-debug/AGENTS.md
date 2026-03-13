# Debug Mode Rules (Non-Obvious Only)

## Critical Debugging Patterns

- **Validation failures provide specific IDs**: When `validate()` fails, error messages include exact edge/vertex/simplex IDs for targeted debugging
- **Topology invariants are strictly enforced**: Use runtime validation to catch adjacency cache desyncs early in development
- **Hash chain verification**: Replay failures indicate step boundary issues - check trace encoding/decoding logic first