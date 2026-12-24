/** What the host selected for this execution. */
export declare const state: { media?: Record<string, string>; [name: string]: unknown };
/** Whether `file` lies in the folder of the page. */
export declare function insideRoot(file: string, base?: string): boolean;
