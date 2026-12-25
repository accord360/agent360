# agent-processors Specification

## Purpose

Enable the application to apply input, context, model, tool and output processors in configured order with terminal denial and persistent redaction.

## Requirements

### Requirement: Ordered processor decisions
The system SHALL apply input, context, model, tool and output processors in configured order with terminal denial and persistent redaction.

#### Scenario: A processor masks a field and the next denies the request
- **WHEN** a processor masks a field and the next denies the request
- **THEN** later processors cannot allow it and diagnostic output contains no masked value
