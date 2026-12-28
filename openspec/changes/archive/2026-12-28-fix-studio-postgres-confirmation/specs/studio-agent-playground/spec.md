## ADDED Requirements

### Requirement: Live confirmations tolerate synchronous storage
The harness SHALL isolate synchronous catalog reads from asynchronous HTTP workers during proof issuance and verification.

#### Scenario: A PostgreSQL-backed confirmation is checked
- **WHEN** Studio requests a live confirmation and submits a mismatched request
- **THEN** the harness rejects execution and subsequent catalog reads succeed
