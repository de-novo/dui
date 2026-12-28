type Data = Record<string, any>;
export function between(track: Data, timing: Data, time: number): [Data, Data, number];
export function shownAt(
  animations: Data[],
  time: number,
  box: Data,
): { corners: number[][]; opacity: number };
