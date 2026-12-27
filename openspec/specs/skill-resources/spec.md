# skill-resources Specification

## Purpose

Enable the application to bind instructions and resources to content hashes and intersect declared capabilities with grants.

## Requirements

### Requirement: Pinned skill activation
The system SHALL bind instructions and resources to content hashes and intersect declared capabilities with grants.

#### Scenario: A skill resource changes after review
- **WHEN** a skill resource changes after review
- **THEN** activation stops until the new revision is authorized

### Requirement: Discover workspace skills with explicit authority
A selected workspace MAY expose filesystem-backed skills from named, readable directories. Discovery SHALL be bounded and separate from activation. Consumers SHALL explicitly opt in to approved skill names and any associated operations.

#### Scenario: Load one skill
- **WHEN** a permitted consumer discovers a skill directory containing a valid SKILL.md and supporting resources
- **THEN** discovery returns safe metadata and a content revision without executing scripts or loading unrelated instructions
- **AND** activation reads only approved content and cannot add tools, connections or execution privileges

#### Scenario: Disambiguate before activation
- **WHEN** two directories or an agent-local declaration and a workspace skill expose the same name
- **THEN** an ambiguous selection fails until the author supplies an explicit qualified source
- **AND** no search order can silently replace an approved skill

#### Scenario: Reject untrusted changes
- **WHEN** content or a referenced resource changes after approval, a path escapes the directory, a grant expires or parsing exceeds limits
- **THEN** activation stops before injecting content, reports a safe reason and requires a valid reviewed revision to proceed
