# grounded-retrieval Specification

## Purpose

Enable the application to version ingestion, chunking and embedding and return ranked excerpts with authorized source citations.

## Requirements

### Requirement: Cited document retrieval
The system SHALL version ingestion, chunking and embedding and return ranked excerpts with authorized source citations.

#### Scenario: Access is revoked between indexing and retrieval
- **WHEN** access is revoked between indexing and retrieval
- **THEN** neither the result nor its citations reveal the revoked source

#### Scenario: Cited document retrieval succeeds
- **WHEN** an authorized user searches an indexed document with a matching passage
- **THEN** the answer cites the matching authorized chunk and source revision
