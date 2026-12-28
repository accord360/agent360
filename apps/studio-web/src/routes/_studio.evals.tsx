import { createFileRoute } from "@tanstack/react-router";
import { EvalsPage } from "../components/EvalsPage";

export const Route = createFileRoute("/_studio/evals")({ component: EvalsPage });
