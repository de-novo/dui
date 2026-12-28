/** A task of the page runs whose time is later than the moment the document settled at. */
export declare const runningTimeDependentCallback: boolean;
export declare const runningTimerCallback: unknown | null;
export declare const TASK_KIND_MESSAGE: "message";
export declare const TASK_PRIORITY_USER_VISIBLE: number;
export declare const runningMessageTarget: object | null;
export declare function enqueueVirtualTask(
  callback: () => void,
  options: {
    kind: string;
    priority: number;
    recurring?: boolean;
    hostCompletion?: boolean;
    messageTarget: object;
    owner: object;
  },
): number;
export declare function dropTimers(owner: object): void;
export declare function installTimers(owner: object, handlerOf: (text: string) => () => void): void;
