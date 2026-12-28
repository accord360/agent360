# Proposal

## Why

Studio currently requires a source access token before a developer can even choose where their project lives. Developers should be able to choose an approved local checkout or authorize GitHub directly from Studio.

A developer who already has a GitHub folder link has to reconstruct its repository, branch and project through separate selectors. In a monorepo, choosing a sibling project by mistake can lead to inspecting the wrong application.

After connecting, developers also need to see which source revision they are inspecting across Studio.

## What Changes

- Start **Connect project** with **Open local repository** and **Connect with GitHub**. Remove the user-facing source access token prompt from initial connection, switching and recovery.
- Let the trusted local host authorize checkout selection. Use browser-based GitHub authorization for hosted projects. Keep connector credentials on the server and keep runtime sign-in independent.
- Show repository, branch, commit and project directory in the shared Studio header for both local and hosted sources.
- Add **Agent360 project location** to Connect project after GitHub authorization. Accept an HTTPS GitHub.com tree link to the project directory.
- Resolve the link through an authorized GitHub installation and preview the exact project and commit before opening.
- Keep manual selection and local checkout access available. Explain missing access and ambiguous links without changing the current connection.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `studio-project-sources` gains local and GitHub connection flows without manual token entry, direct selection by GitHub project folder URL and persistent source revision visibility.

## Impact

This affects the Studio picker and header, source session gateway, local connector and Compose wiring, GitHub authorization endpoints, tests and setup guides. Operators configure integrations once. Existing CLI credentials remain supported. Existing connector grants, discovery and revision checks remain authoritative. No runtime, build or deployment changes.
