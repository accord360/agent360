# Portable routing

Use `releases::check` with a trusted compiled migration suite specific to an
operation and version pair. Report unknown when evidence is missing.
`packages/sdk/tests/releases.rs` exercises a synthetic renamed API alongside
verified, unsupported and unknown dispositions. It establishes no third-party
compatibility.

Provision an Environment per trusted tenant, application and installation.
The first promotion initializes a local deployment record. Supply a provenance
check against reviewed artifacts, definitions and compatibility evidence,
and the expected revision for every promotion. Resolve a verified run ID
once before dispatch. Use its pinned artifact for all continuations. Roll
back by promoting a previously reviewed artifact with the latest revision.
An outage of the promotion service does not interrupt local resolution.
The host provides actual worker routing, artifact storage and review.

Backup copies deployment metadata and pins for restore into an empty target
in the same project and tenant. Validate artifact availability at restore.
Move SQL execution data separately using the execution guide. Identity
policies and audit records remain installation-local. Only accept authenticated
increasing revisions. Bind the verified issuer and subject to a scoped opaque
ID, supply a live permission check and recheck before each operation.
Offline permissions expire at the supplied deadline. A local ring retains
the latest 1024 role decisions. Hosts must export longer audit history.

Run `cargo test --locked -p agent360-sdk --test releases` for isolated rollback,
restore, control plane outage and stale policy fixtures.
