// Real screens of open-source apps, drawn by dui in the public demo. To replace one, save the
// demo's rendering of the route at 1440 × 864 as WebP in assets/screens.
import type { ImageMetadata } from "astro";
import chronicleAnalytics from "./assets/screens/chronicle-analytics.webp";
import chronicleChat from "./assets/screens/chronicle-chat.webp";
import studioAnalytics from "./assets/screens/studio-admin-analytics.webp";
import studioCalendar from "./assets/screens/studio-admin-calendar.webp";
import studioCrm from "./assets/screens/studio-admin-crm.webp";
import studioDefault from "./assets/screens/studio-admin-default.webp";

interface App {
  name: string;
  /** Key of the run in the public demo. */
  run: string;
}

interface Screen {
  app: App;
  title: string;
  image: ImageMetadata;
}

const studio: App = { name: "Studio Admin", run: "next-shadcn-admin" };
const chronicle: App = { name: "Chronicle", run: "shadcn-store" };

export const apps = [studio, chronicle];

export const screens: Screen[] = [
  { app: studio, title: "Analytics", image: studioAnalytics },
  { app: chronicle, title: "Analytics", image: chronicleAnalytics },
  { app: chronicle, title: "Chat", image: chronicleChat },
  { app: studio, title: "Pipeline", image: studioCrm },
  { app: studio, title: "Customers", image: studioDefault },
  { app: studio, title: "Calendar", image: studioCalendar },
];
