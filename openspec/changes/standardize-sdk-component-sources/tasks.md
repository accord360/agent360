# Tasks

## 1. Map the SDK and migrate GTM

- [x] 1.1 Inventory SDK registrations, existing catalog descriptors and project bindings. Define a versioned public manifest with stable component keys, owners, typed settings, dependencies, approved source references and digests. Verify deterministic output for shared definitions and explicit read-only reasons for unsupported writers. Reconcile all GTM registrations against the component tree, including inline and shared components, project-owned declarations and system-managed references.
- [x] 1.2 Extend project mappings for shared files and typed changes. Verify deterministic diffs for GTM Markdown, JSON, Rust handlers and workflow definitions against a clean checkout. Migrate GTM defaults, portable model policy, webhook, schedules, bindings and test inputs into the component tree. Update includes, module wiring, source map, defaults writer, fixtures and layout documentation together.

## 2. Edit project-owned components

- [x] 2.1 Route agent versions, tool assignments, surface settings, triggers, skill resources and sandbox policies through declared writers where supported. Exercise portable settings, missing writers and authorization across all affected owners. Replace the fixed five-folder test and Studio kind filter with registry-based coverage checks. Test authorized review of each GTM project kind, a new resource kind, and denial for unowned or inaccessible files.
- [x] 2.2 Convert supported Create new, rename and retirement actions into reviewed source, registration and mapping diffs. Test browser draft import, unresolved references, new untracked files, interrupted edits and blocked operations with no database fallback.

## 3. Define the public project authoring API

- [x] 3.1 Add the typed project declaration, registration validation and SDK exports. Test duplicate identities, missing and wrong-kind references, unsupported versions and atomic failure before host installation. Preserve the existing executable registry.
- [x] 3.2 Extend scaffolding and documentation with a minimal public SDK example. Compile it independently, attach one tool to only one of two agents and prove offline invocation and denial. Confirm an unregistered file cannot activate code.
- [x] 3.3 Derive deterministic ownership metadata from the validated project. Implement generation, compatibility reads and drift checks. Test a clean rebuild, a moved definition, index-only edits, shared owners and prompt-only diffs. Recheck 1.1 and 1.2 against generated mappings.

## 4. Make GTM the reference application

- [x] 4.1 Capture the current fixture baseline. Introduce the project entry point and keep the host responsible for startup, adapter resolution and recovery. Replace hidden registrations in model and binding helpers with explicit typed exports.
- [x] 4.2 Refactor both agents to select named model, memory, tool, processor, policy and surface definitions. Extract lead qualification and verified follow-up processing, isolate fixture providers and preserve exact prompts. Test incomplete input, one authorized qualification, follow-up reuse, thread boundaries and HR isolation.
- [x] 4.3 Split all eight active workflows into dedicated modules. Retain shared and inline step identity, node effects, approvals, versioned recovery and graph behavior. Compare the pre-migration and migrated offline results.
- [x] 4.4 Register typed webhooks, schedules, notifications and logical storage requirements through the project. Preserve JSON-backed trigger review, legacy IDs, assignments and defaults. Prove migration safety and document the handoff to workspace storage.

## 5. Exercise project resources and complete component construction

- [x] 5.1 Add SDK declaration types and typed handles for project tables, runtime workspaces and sandbox policies. Register both table schemas and the report resources through the project entry point. Validate capabilities, references and safe Studio inspection using offline adapters.
- [x] 5.2 Implement the explicitly enabled qualification report workflow. Prove the default eight workflows stay unchanged and the enabled ninth validates input, records one assessment and returns a scoped report handle. Test missing declarations, restricted access and render retries with synthetic data. Keep qualification itself pure.

- [x] 5.3 Audit every GTM export and scaffolded kind against the typed construction contract. Record its module, identity, dependencies, build result and authorized consumers in the authoring guide. Identify helpers, settings and generated records separately.
- [x] 5.4 Extend SDK construction and validation for the gaps in 5.3. Compile each kind independently with offline dependencies, compare assembled identities and behavior, and reject placeholders, cycles and invalid references before activation.
- [x] 5.5 Replace GTM storage flags with a named typed storage export and an offline factory in `storage/primary.rs`. Prove a selected fixture is constructed once, inspection constructs nothing and failure leaves no partially installed project. Document the handoff to workspace storage.
- [x] 5.6 Build independent GTM and HR memory components. Verify explicit storage references, independent eight-entry defaults, authorized thread boundaries, retention, write controls and no changes to default chat. Document the policy and access rules.
- [x] 5.7 Exercise opt-in working facts and semantic recall with offline dependencies. Test validation, mutation rights, expiration, deletion, bounded authorized ranking and missing or incompatible dependencies. Verify defaults perform no embedding calls.
- [x] 5.8 Migrate remaining configuration fragments and trigger lookups to typed module constructors. Verify built-in and Studio-created trigger behavior, reviewed JSON edits, retirement, stable IDs, no hidden registrations and accurate Studio and CLI ownership. Update the GTM guide.

## 6. Verify the complete authoring experience

- [x] 6.1 Separate authored definitions, settings and relationships, and system and development records in Studio and CLI. Verify per-kind counts, authorized usages, inline step navigation, search, restored filters, legacy links, read-only reasons and extension kinds.
- [x] 6.2 Recheck 2.1 and 2.2 with generated ownership. Exercise a shared step change, a tool assignment, a prompt-only edit and a supported trigger lifecycle operation in a disposable checkout. Reject stale, unsafe and partially authorized edits without changing running behavior.
- [x] 6.3 Build the documented GTM example from a clean checkout. Verify CLI, API and Compose Studio agree before and after a reviewed edit and rebuild. Test offline execution, retained approvals and unchanged access to prior runs without provider calls or Slack messages. Record the migration map and results.
