## Why
Local development needs one Compose entry point for Studio and the remaining GTM example.
## What Changes
Include signed HTTP Slack delivery via ngrok and project-specific Studio in both profiles and remove Echo Agent and Workflow Lab.
## Capabilities
### New Capabilities
- `local-stack` covers the profile selection and example inventory.
### Modified Capabilities
- `example-app-organization` retains GTM as the only runnable example application.
## Impact
Compose, Cargo workspace, offline checks and developer documentation change.

## Developer access
Enable reusable developer credentials for private Compose Studio access while retaining direct loopback behavior.
