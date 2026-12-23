import { createFileRoute } from "@tanstack/react-router";
import { Studio } from "../components/Studio";
import { studioSearch } from "../navigation";
export const Route = createFileRoute("/_studio")({
  component: Studio,
  validateSearch: studioSearch,
});
