import { createFileRoute } from "@tanstack/react-router";
import { DashboardPage } from "../components/Studio";
export const Route = createFileRoute("/_studio/")({ component: DashboardPage });
