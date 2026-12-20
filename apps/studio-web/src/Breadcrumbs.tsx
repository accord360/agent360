import { Fragment } from "react";
import {
  RegistryBreadcrumb,
  BreadcrumbList,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from "@accord360/ui";
import { House } from "lucide-react";

export type Crumb = { label: string; href?: string; go?: () => void };
export function Breadcrumbs({ path }: { path: Crumb[] }) {
  return (
    <RegistryBreadcrumb className="breadcrumbs" aria-label="Current location">
      <BreadcrumbList>
        {path.map(({ label, go, href }, index) => (
          <Fragment key={index}>
            {index > 0 && <BreadcrumbSeparator />}
            <BreadcrumbItem>
              {index === path.length - 1 ? (
                <BreadcrumbPage title={label}>{label}</BreadcrumbPage>
              ) : (
                <BreadcrumbLink
                  title={label}
                  href={href}
                  aria-label={label}
                  onClick={(e) => {
                    if (e.ctrlKey || e.metaKey || e.shiftKey || e.altKey)
                      return;
                    e.preventDefault();
                    go?.();
                  }}
                >
                  {index === 0 ? <House size={15} /> : label}
                </BreadcrumbLink>
              )}
            </BreadcrumbItem>
          </Fragment>
        ))}
      </BreadcrumbList>
    </RegistryBreadcrumb>
  );
}
