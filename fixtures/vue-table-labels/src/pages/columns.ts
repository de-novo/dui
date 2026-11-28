import { h } from "vue";
import { phases as options } from "./phases";
import Command from "./Command.vue";

export const columns = [
  {
    accessorKey: "phase",
    header: "Phase",
    cell: ({ row }) => {
      const found = options.find((entry) => entry.code === row.getValue("phase"));
      if (!found) return null;
      return h("span", {}, found.description);
    },
  },
  { id: "command", cell: () => h(Command) },
];
