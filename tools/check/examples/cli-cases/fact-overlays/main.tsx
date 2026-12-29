import { useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import * as Dialog from "@radix-ui/react-dialog";

function Sheet({
  isOpen,
  title,
  children,
}: {
  isOpen: boolean;
  title: string;
  children: ReactNode;
}) {
  if (!isOpen) return null;
  return (
    <section
      role="dialog"
      aria-modal="true"
      aria-label={title}
      style={{ position: "fixed", right: 0, top: 0, width: 300, height: 400, background: "#eee" }}
    >
      {children}
    </section>
  );
}

function App() {
  const [confirmOpen] = useState(false);
  const [sheetOpen] = useState(false);
  return (
    <main>
      <h1>Projects</h1>
      <div role="menu">
        <div role="menuitem">Invite teammates…</div>
      </div>
      <button
        type="button"
        onClick={() => {
          document.title = "clicked";
        }}
      >
        Refresh
      </button>
      <Dialog.Root>
        <Dialog.Content title="Invite teammates">
          <p>Send an invite link.</p>
        </Dialog.Content>
      </Dialog.Root>
      <dialog open={confirmOpen} style={{ width: 300, height: 150 }}>
        <h2>Delete project</h2>
      </dialog>
      <Sheet isOpen={sheetOpen} title="Filters">
        <p>Status</p>
      </Sheet>
    </main>
  );
}
createRoot(document.getElementById("app")!).render(<App />);
