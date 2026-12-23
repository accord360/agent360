import {
  HeadContent,
  Outlet,
  Scripts,
  createRootRoute,
} from "@tanstack/react-router";
import { productPalettes, ThemeRoot } from "@accord360/ui";
import { I18nProvider } from "@accord360/ui/i18n";
import "../style.css";
import { NotFound } from "../components/NotFound";

export const Route = createRootRoute({
  notFoundComponent: NotFound,
  head: () => ({
    links: [
      { rel: "manifest", href: "/site.webmanifest" },
      {
        rel: "icon",
        href: "/color-symbol.svg",
        sizes: "any",
        type: "image/svg+xml",
      },
      { rel: "apple-touch-icon", href: "/apple-touch-icon.png" },
    ],
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1" },
      { title: "Agent360 Studio" },
    ],
  }),
  component: () => (
    <html lang="en">
      <head>
        <HeadContent />
      </head>
      <body>
        <I18nProvider locale="en">
          <ThemeRoot
            palettes={productPalettes}
            defaultTheme="system"
            paletteStorageKey="agent360.palette"
            storageKey="agent360.theme"
          >
            <Outlet />
          </ThemeRoot>
        </I18nProvider>
        <Scripts />
      </body>
    </html>
  ),
});
