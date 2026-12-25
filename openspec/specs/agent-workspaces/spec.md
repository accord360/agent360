# agent-workspaces Specification

## Purpose

Enable the application to restrict artifact handles to authorized namespaces, mount modes and resource lifetimes.

## Requirements

### Requirement: Isolated artifact access
The system SHALL restrict artifact handles to authorized namespaces, mount modes and resource lifetimes.

#### Scenario: A write resolves outside its mount through a symbolic link
- **WHEN** a write resolves outside its mount through a symbolic link
- **THEN** the operation fails before modifying any file
