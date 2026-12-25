# Working facts and citations

Use `agent360_sdk::knowledge::Knowledge` with an authenticated resource
and a live per-thread and per-document policy. The caller supplies reviewed
facts independently of automatic conversation history. Writes require
future expiry, edits require the current fact revision, and derived threads
retain a reference. Changes revoke derived access. Expired facts become
unreadable. Delete them explicitly to reclaim storage. A compaction reads
at most 32 KiB and checks all source revisions and grants again on publication
and access. Summaries are bounded to 2 KiB.

The exact index shares one 8 MiB CAS snapshot per resource. Supply chunks
from a trusted ingestion worker with an advancing source revision, chunker
and embedding version. Keep original documents in the source system. The
reference index loads the snapshot in trusted host memory and filters access
before scoring any candidate. It computes squared Euclidean distance for
finite vectors up to 4096 dimensions. The host supplies remaining context
bytes after working facts and renders each excerpt with its source,
revision and chunk. Retry stale writes from a fresh snapshot.

Run `cargo test --locked -p agent360-sdk --test knowledge` to check deletion,
stale summaries, authorization before top-k and indexed citations after
revocation. This suite uses deterministic vectors and no vendor connection.
