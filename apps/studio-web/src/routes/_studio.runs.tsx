import { createFileRoute } from "@tanstack/react-router";
import { RunsPage } from "../components/Studio";
export const Route = createFileRoute("/_studio/runs")({ component: RunsPage });
