import { createFileRoute } from "@tanstack/react-router";
// OAuth is completed by Axum before the SPA fallback.
export const Route = createFileRoute("/auth/github/callback")({});
