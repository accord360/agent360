import { useSession } from "../components/Studio";
import { DeploymentPanel } from "../components/project/DeploymentPanel";
function Diagnostics() {
  const { rights, app } = useSession().editor;
  return (
    <>
      <ProjectBrowser />
      {rights.reviewed_deployment && (
        <DeploymentPanel
          key={JSON.stringify([app.workspace, app.application, app.generation])}
        />
      )}
    </>
  );
}
import { createFileRoute } from "@tanstack/react-router";
import { ProjectBrowser } from "../components/project/ProjectBrowser";

export const Route = createFileRoute("/_studio/components")({
  component: Diagnostics,
});
