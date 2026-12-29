import { dates } from "./calendar-interop.mts";

type Data = Record<string, any>;

export const numbersAround = (rule: Data, values: Data) => dates("numbersAround", rule, values);
export const wheelsOf = (
  columns: Record<string, { rows: number; of?: string }>,
  values: Data,
  locale: string,
) => dates("wheelsOf", columns, values, locale);
