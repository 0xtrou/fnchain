// Client panels of the billing page, grouped so the server page reads like a layout.
import { CancelButton, CapEditor, PlanChange, TopUp } from "@/components/BillingPanels";

export const BillingPanels = { Cancel: CancelButton, Cap: CapEditor, Change: PlanChange, TopUp };
