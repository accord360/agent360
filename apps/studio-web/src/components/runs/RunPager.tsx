import {
  ArrowRight,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
} from "lucide-react";

type Props = {
  offset: number;
  limit: number;
  count: number;
  total: number;
  onPage: (offset: number, limit: number) => void;
};

export function RunPager({ offset, limit, count, total, onPage }: Props) {
  if (!total || !count) return null;
  const page = Math.floor(offset / limit) + 1;
  const pages = Math.ceil(total / limit);
  function go(next: number) {
    if (Number.isInteger(next) && next >= 1 && next <= pages && next !== page)
      onPage((next - 1) * limit, limit);
  }
  return (
    <nav className="runs-pager" aria-label="Run pagination">
      <span className="pager-count" aria-live="polite" aria-atomic="true">
        {(offset + 1).toLocaleString()}–{(offset + count).toLocaleString()} of{" "}
        {total.toLocaleString()} {total === 1 ? "run" : "runs"}
      </span>
      <span className="pager-size">
        <select
          aria-label="Runs per page"
          value={limit}
          onChange={(event) => onPage(0, Number(event.target.value))}
        >
          {[10, 25, 50].map((size) => (
            <option key={size} value={size}>
              {size} per page
            </option>
          ))}
        </select>
        <ChevronDown aria-hidden="true" size={14} viewBox="3 3 18 18" />
      </span>
      <div className="pager-nav">
        <button
          type="button"
          disabled={page === 1}
          onClick={() => go(page - 1)}
        >
          <ChevronLeft size={15} aria-hidden="true" />
          Previous
        </button>
        {pages > 2 ? (
          <form
            key={page}
            onSubmit={(event) => {
              event.preventDefault();
              const input = event.currentTarget.elements.namedItem(
                "page",
              ) as HTMLInputElement;
              go(input.valueAsNumber);
            }}
          >
            Page
            <input
              type="number"
              name="page"
              inputMode="numeric"
              aria-label="Go to page"
              min={1}
              max={pages}
              required
              defaultValue={page}
              onFocus={(e) => e.currentTarget.select()}
              onKeyDown={(e) => {
                if (e.key === "Escape") e.currentTarget.value = String(page);
              }}
            />
            of {pages.toLocaleString()}
            <button
              type="submit"
              aria-label="Go to page number"
              title="Go to page"
            >
              <ArrowRight size={15} aria-hidden="true" />
            </button>
          </form>
        ) : (
          <span aria-current="page">
            Page {page} of {pages}
          </span>
        )}
        <button
          type="button"
          disabled={page === pages}
          onClick={() => go(page + 1)}
        >
          Next
          <ChevronRight size={15} aria-hidden="true" />
        </button>
      </div>
    </nav>
  );
}
