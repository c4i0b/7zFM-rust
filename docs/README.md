# Docs index

One policy per doc. Trust labels: `live` (maintained truth), `reference` (stable background), `proposal` (planned, not implemented), `historical` (past decisions, not current truth).

- development.md (live): host contract, tooling container, credentials, weekly bump, CI and coding policy. Consult before changing tooling, workflows or credentials.
- architecture.md (live): crate and module responsibility map, structural rules (sole argv producer, one validation gate, split trigger), data flow, the 7zz contract, password and path-safety policy, and the command registry. Consult before adding crates or moving logic between them.
- roadmap.md (live): the ordered task list, done and planned. Update it in the same commit that lands or drops behavior.
- tasks.md (live): the delegation queue with per-task Definition of Done. Consult before picking up or generating delegated work.
- testing.md (live): test pyramid, one-behavior-one-layer and async-seam rules, fixture discipline, command-dispatch pinning, and the guardrails with their enforcement pointers. Consult before writing tests.
- stack.md (reference): the essential stack libraries, their role here and where to read. Consult when adding GUI features or dependencies.
- features.md (reference): the as-is feature inventory taken from the two reference projects. Consult when planning UI work.
- decisions.md (historical): the CLI vs library vs hybrid comparison with the owner decision recorded (Option A for the as-is wave). Read before reopening the backend question.
