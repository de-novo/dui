import { fileURLToPath } from "node:url";
export default {
  resolve: {
    alias: { "react-router": fileURLToPath(new URL("./src/mini-router.tsx", import.meta.url)) },
  },
  plugins: [
    {
      name: "runtime-config",
      configureServer(server: {
        middlewares: {
          use(
            path: string,
            fn: (
              req: unknown,
              res: { setHeader(k: string, v: string): void; end(s: string): void },
            ) => void,
          ): void;
        };
      }) {
        server.middlewares.use("/runtime-config.js", (_req, res) => {
          res.setHeader("content-type", "text/javascript");
          res.end("window.__CONFIG = { title: 'OMS' };");
        });
      },
    },
  ],
};
