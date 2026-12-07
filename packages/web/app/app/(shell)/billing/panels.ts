// Client panels of the billing page, grouped so the server page reads like a layout.
import { CancelButton, PlanChange, ScheduledChange, TopUp } from "@/components/BillingPanels";

export const BillingPanels = { Cancel: CancelButton, Change: PlanChange, Scheduled: ScheduledChange, TopUp };
