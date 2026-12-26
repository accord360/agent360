import { createFileRoute } from "@tanstack/react-router";
import {
  ProjectSettings,
  Integrations,
} from "../components/composition/Access";
import { useSession } from "../components/Studio";
export const Route = createFileRoute("/_studio/settings")({
  component: Settings,
});
function Settings() {
  return useSession().editor.query.tab === "apps" ? (
    <Integrations apps />
  ) : (
    <ProjectSettings />
  );
}
