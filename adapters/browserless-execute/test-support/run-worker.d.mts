type Report = { html: string; missingBrowserApis?: string[] };
export declare function runWorker(
  html: string,
  options?: { state?: object; files?: Record<string, string>; boxes?: object },
): Report;
