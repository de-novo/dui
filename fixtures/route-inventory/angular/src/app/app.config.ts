import { routes } from "./app.routes";

declare function provideRouter(input: unknown): unknown;

export const appConfig = { providers: [provideRouter(routes)] };
