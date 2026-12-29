import { useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import * as Tabs from "@radix-ui/react-tabs";

type SettingsTab = "account" | "billing" | "security";

export function SettingsModal() {
  const [open] = useState<boolean>(false);
  const [tab] = useState<SettingsTab>("account");
  return (
    <Dialog.Root open={open}>
      <Tabs.Root value={tab} />
    </Dialog.Root>
  );
}
