import { createFileRoute } from "@tanstack/react-router";
import { CatalogPage } from "../components/CatalogPage";
export const Route = createFileRoute("/_studio/triggered-workflows")({
  component: CatalogPage,
});
