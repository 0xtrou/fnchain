"use server";

import { redirect } from "next/navigation";
import { backend } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";

export type PayState = { error?: string };

export async function startPayment(token: string, prev: PayState): Promise<PayState> {
  void prev;
  let url: string;
  try {
    url = (await backend().payCheckout(token)).checkout_url;
  } catch (e) {
    return { error: isApiError(e) ? e.message : "Could not start the payment. Try again." };
  }
  redirect(url);
}
