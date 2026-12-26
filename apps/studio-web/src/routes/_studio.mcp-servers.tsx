import { createFileRoute } from "@tanstack/react-router";
import { Integrations } from "../components/composition/Access";
export const Route = createFileRoute("/_studio/mcp-servers")({
  component: () => <Integrations />,
});
