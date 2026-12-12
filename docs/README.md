# Docs index

One policy per doc. Trust labels: `live` (maintained truth), `reference` (stable background), `proposal` (planned, not implemented), `historical` (past decisions, not current truth).

Line budgets, declared in `tools/test_doc_size.py` and enforced by tools-test: AGENTS.md 60, README.md 30, development.md 130, architecture.md 120, roadmap.md 140, tasks.md 115, testing.md 60, stack.md 80, modeling.md 80, features.md 200, parity.md 130, gaps.md 180, ATTRIBUTION.md 20, decisions.md 115. The generated checklist is exempt.

Source growth: every `crates/*/src/**/*.rs` file has an 1800-line budget in the same script and tools-test; there are no generated-source exceptions.

- development.md (live): host contract, tooling container, credentials, weekly bump, CI and coding policy. Consult before changing tooling, workflows or credentials.
- architecture.md (live): crate and module responsibility map, structural rules (sole argv producer, one validation gate, split trigger), data flow, the 7zz contract, password and path-safety policy, and the command registry. Consult before adding crates or moving logic between them.
- roadmap.md (live): the ordered task list, done and planned. Update it in the same commit that lands or drops behavior.
- modeling.md (live): the port's shape, test pyramid, non-negotiable seams and the TDD/delegation rules every task agent follows. Consult before picking up a task.
- tasks.md (live): the short index of the delegation queue (id, title, status, priority, link). Consult before picking up or generating delegated work.
- tasks/ (live): one file per task under `docs/tasks/<ID>.md`, holding status, purpose, scope, dependencies, DoD and the landing note. Linked collectively from tasks.md, not individually indexed here; exempt from the README index rule.
- testing.md (live): test pyramid, one-behavior-one-layer and async-seam rules, fixture discipline, command-dispatch pinning, and the guardrails with their enforcement pointers. Consult before writing tests.
- stack.md (reference): the essential stack libraries, their role here and where to read. Consult when adding GUI features or dependencies.
- features.md (reference): the as-is feature inventory taken from the two reference projects. Consult when planning UI work.
- parity.md (live): authoritative source-derived parity assessment, dimensions, measured vs estimated coverage, denominator, the extensions excluded from that denominator and revision history. Consult before claiming replication.
- parity-checklist.md (live, generated): one row per upstream item with status and evidence pointers, plus the extensions table for features ours alone adds; regenerated from `parity/catalog.toml`, never hand-edited, and exempt from the doc-size/index guard because its length is set by the catalog, not by prose. Consult for the claim behind a row.
- gaps.md (live): ranked parity gaps with evidence, affected surface, estimates and tracking tasks, plus the explicit decisions that are not gaps. Consult before planning parity work.
- ATTRIBUTION.md (reference): upstream-derived assets and their licenses. Consult when adding or auditing embedded resources.
- decisions.md (historical): the CLI vs library vs hybrid comparison with the owner decision recorded (Option A for the as-is wave), the T11 revisits of the tree pane and browsing-model decisions, and the 2026-12-10 decision to stay with egui. Read before reopening those questions.
