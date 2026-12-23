import { Link } from "@tanstack/react-router";
import "./NotFound.css";
export function NotFound() {
  return (
    <main className="welcome">
      <section className="panel missing-page">
        <img width="44" height="44" src="/color-symbol.svg" alt="Agent360" />
        <small>Studio · 404</small>
        <h1>Page not found</h1>
        <p>
          This address doesn’t match a Studio page. Open the dashboard to find
          agents, workflows and runs.
        </p>
        <Link to="/" search={{}}>
          Back to Dashboard
        </Link>
      </section>
    </main>
  );
}
