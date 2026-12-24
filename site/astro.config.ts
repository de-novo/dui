import { defineConfig, passthroughImageService } from "astro/config";

export default defineConfig({
  site: "https://dui.sh",
  // Keep the published addresses: /cli.html, not /cli/.
  build: { format: "file" },
  image: { service: passthroughImageService() },
  devToolbar: { enabled: false },
});
