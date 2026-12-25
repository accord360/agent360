import { createFileRoute } from "@tanstack/react-router";
import { ProjectBrowser } from "../components/project/ProjectBrowser";

export const Route = createFileRoute("/_studio/components")({
  component: ProjectBrowser,
});
