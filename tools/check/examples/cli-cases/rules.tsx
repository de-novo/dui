import { create } from "zustand";
import { createSlice } from "@reduxjs/toolkit";
import { atom } from "jotai";
import { createMachine } from "xstate";
import { useForm } from "react-hook-form";
import { picklist } from "valibot";
import { createBrowserRouter, useSearchParams } from "react-router";

export const useCartStore = create(() => ({ open: false as boolean, mode: "grid" as "grid" | "list" }));
export const filterSlice = createSlice({ name: "filter", initialState: { status: "all" as "all" | "active" } });
export const themeAtom = atom<"light" | "dark">("light");
export const checkoutMachine = createMachine<"idle" | "submitting" | "done">({ initial: "idle" });
export const statusSchema = picklist(["draft", "published"] as const);
export const router = createBrowserRouter([{ path: "/checkout" }]);

export function Drawer(_props: { open: boolean; variant: 'compact' | 'expanded' }) { return null; }
export function StaticBadge(_props: { variant: 'info' | 'warn' }) { return null; }

export function CheckoutForm() {
  const form = useForm<{ email: string }>();
  const [params] = useSearchParams();
  const step = params.get("step");
  const variant: "compact" | "expanded" = form.formState.isSubmitting ? "compact" : "expanded";
  return (
    <div>
      <Drawer open={form.formState.isSubmitting} variant={variant} />
      <StaticBadge variant="info" />
      <dialog open={form.formState.isSubmitting} />
      <button type="button" aria-expanded={form.formState.isSubmitting} disabled={form.formState.isSubmitting}>Save</button>
      <div role="tabpanel" aria-hidden={!form.formState.isSubmitting}>
        {form.formState.isSubmitting ? "Saving" : step === "confirm" ? "Confirm" : "Edit"}
      </div>
    </div>
  );
}
