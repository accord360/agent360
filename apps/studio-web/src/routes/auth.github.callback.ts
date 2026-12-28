import { createFileRoute } from "@tanstack/react-router";
export const Route = createFileRoute("/auth/github/callback")({
  server: {
    handlers: {
      GET: async ({ request }) => {
        const { githubCallback } = await import("../api/sourceHandlers.server");
        return githubCallback(request);
      },
    },
  },
});
