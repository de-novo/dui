// The DOM engine freezes the facts about its window when it loads them. Only that one module
// and its screen, which copies that record, load between this file and `environment.mts`, which
// puts `Object.freeze` back.
export const freeze = Object.freeze;
Object.freeze = ((value: unknown) => value) as typeof freeze;
