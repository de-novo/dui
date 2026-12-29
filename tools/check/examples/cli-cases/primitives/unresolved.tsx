import { definePrimitive } from "@ui-sdk/core";
type ProbeOptions = { value?: string };
export const unresolvedProbe = definePrimitive({
  name: "unresolved-probe",
  options: { value: "string" },
  state: (options: ProbeOptions) => ({ value: options.value ?? "" }),
  api: () => ({}),
  slots: (slot) => ({
    result: slot({ present: (state) => state.value.includes("inventory") }),
  }),
});
