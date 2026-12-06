import type { RouteRecordInfo } from "vue-router";

declare module "vue-router/auto-routes" {
  export interface RouteNamedMap {
    "/": RouteRecordInfo<"/", "/", Record<never, never>, Record<never, never>, never>;
    "/nights": RouteRecordInfo<
      "/nights",
      "/nights",
      Record<never, never>,
      Record<never, never>,
      "/nights/" | "/nights/perseid"
    >;
    "/nights/": RouteRecordInfo<
      "/nights/",
      "/nights",
      Record<never, never>,
      Record<never, never>,
      never
    >;
    "/nights/perseid": RouteRecordInfo<
      "/nights/perseid",
      "/nights/perseid",
      Record<never, never>,
      Record<never, never>,
      never
    >;
  }

  export interface _RouteFileInfoMap {
    "src/pages/index.vue": {
      routes: "/";
      views: never;
      pathParamNames: never;
    };
    "src/pages/nights.vue": {
      routes: "/nights";
      views: "default";
      pathParamNames: never;
    };
    "src/pages/nights/index.vue": {
      routes: "/nights/";
      views: never;
      pathParamNames: never;
    };
    "src/pages/nights/perseid.vue": {
      routes: "/nights/perseid";
      views: never;
      pathParamNames: never;
    };
  }
}

export {};
