# Design

## Context

The server has no catalog and effects run only after hydration. Enabling the form on mount exposes it throughout discovery.

## Goals / Non-Goals

Prevent premature prompts while preserving existing session and server selection behavior. Authentication policy stays unchanged.

## Decisions

Render an accessible status until the initial refresh settles. Give managed discovery and loaded catalogs precedence. Track completion independently of later refreshes so edits and disconnects retain their existing behavior. A timer would still flash on slow connections.

## Risks / Trade-offs

A stalled request keeps the status visible until the transport settles. Rejections retain the existing connection fallback without displaying raw errors.
