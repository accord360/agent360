# local-stack Specification

## Purpose

Provide a local GTM development stack with private Studio access, persistent application data and Slack-only HTTP ingress.

## Requirements

### Requirement: Local profiles
The full profile SHALL include Postgres, GTM API, Slack tunnel validation, ngrok and Studio on 127.0.0.1:3000 and wait for the GTM API.
Both full and gtm-agents SHALL include example-gtm-agents-postgres, example-gtm-agents-harness and example-gtm-agents-studio-web. Both profiles SHALL include slack-tunnel-check and ngrok, with HTTP mode and only HTTPS POSTs to GTM events and interactivity allowed through the tunnel. The offline demo remains opt-in.
#### Scenario: Local connection
- **WHEN** the API is healthy and Studio starts
- **THEN** both profiles publish Studio at 127.0.0.1:3000 and the harness at 127.0.0.1:8000 by default. Studio and ngrok reach the harness internally on port 3600.

### Requirement: Example inventory
Cargo SHALL retain only GTM under apps/examples.
#### Scenario: Build workspace
- **WHEN** Cargo resolves the locked workspace
- **THEN** neither Echo Agent nor Workflow Lab is required

### Requirement: Private Studio access
Both GTM profiles SHALL support reusable Studio login over a private socket and keep administrative access off the ordinary API and ngrok.
#### Scenario: Configured developer
- **WHEN** a developer supplies a valid distinct Studio token from the shell or ignored .env
- **THEN** the shell takes precedence and Studio accepts it without logging or returning the token
#### Scenario: Generated developer credential
- **WHEN** the configured credential is absent or empty
- **THEN** the harness creates a private project token once, retains it across restarts and prints a local retrieval command
#### Scenario: Invalid token
- **WHEN** a token is malformed or equals the chat credential
- **THEN** startup fails with a redacted explanation
