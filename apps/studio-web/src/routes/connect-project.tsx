import { createFileRoute } from "@tanstack/react-router";
import { ConnectProject } from "../components/project/ConnectProject";
export const Route = createFileRoute("/connect-project")({
  component: ConnectProject,
});
