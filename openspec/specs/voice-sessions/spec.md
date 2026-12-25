# voice-sessions Specification

## Purpose

Enable the application to require recording permission and bound capture, synthesis and playback queues by session.

## Requirements

### Requirement: Interruptible audio sessions
The system SHALL require recording permission and bound capture, synthesis and playback queues by session.

#### Scenario: Permission is revoked during playback and capture
- **WHEN** permission is revoked during playback and capture
- **THEN** capture stops and buffered session audio is discarded
