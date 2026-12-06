// The legal documents (terms, privacy, disclaimer). The notice below is also printed on every image
// and document the visual APIs make; tests/disclaimer.test.ts keeps it equal to packages/shared/render/src/brand.rs.
// Items that depend on the legal entity, a number or a jurisdiction are placeholders for counsel.

export const INVOICE_NOTICE = "Prepared with Snapfzz from the details provided by the issuer.";
export const DISCLAIMER = "For analytics, research and educational use only. Not legal, tax, accounting or investment advice, and not an official record.";

export type Block = string | { list: string[] };
export type Section = { title: string; body?: Block[]; placeholder?: string };
export type LegalDoc = { title: string; intro?: string; sections: Section[] };

const terms: LegalDoc = {
  title: "Terms of service",
  intro: "These terms apply to your use of the Snapfzz website, APIs, MCP server and command line tool. By creating an account, creating a key or calling an API you accept them.",
  sections: [
    { title: "1. Who we are", placeholder: "Legal entity, registered address and contact email, from counsel" },
    {
      title: "2. The service",
      body: [
        "Snapfzz offers small functional APIs: you send an input and get an output. Examples are decoding a transaction, quoting a swap, drawing a chart or building a PDF.",
        "We do not hold funds, we do not execute trades and we do not decide anything for you. The result of a call is only as good as the input you send and the data sources it relies on.",
      ],
    },
    {
      title: "3. Your account and API keys",
      body: [
        "You are responsible for everything done with your account, your keys and the agents or apps you connect to them. Keep keys secret, rotate a key you think is exposed, and tell us if you suspect misuse.",
        "Give us accurate sign-in details and keep them current. One person or company may not run many accounts to get around limits.",
      ],
    },
    {
      title: "4. Plans, credits and payment",
      body: [
        "Calls are paid with credits. A call that fails costs no credits. Plans, prices, included credits, benefits and draws are those shown on the pricing page when you buy.",
        "Payments are handled by our merchant of record, who is the seller of record for taxes and invoicing.",
      ],
      placeholder: "Renewals, prepaid credits and top-ups, expiry, refunds and chargebacks, from counsel",
    },
    {
      title: "5. Non-custodial service",
      body: [
        "We never ask for, store or use private keys, seed phrases or mnemonics. Do not send them. APIs return unsigned transactions; you sign and send them yourself, and blockchain transactions cannot be reversed.",
      ],
    },
    {
      title: "6. Information, not advice",
      body: [
        "Everything the service returns is information computed from your input. It is not legal, tax, accounting, financial, investment or trading advice, and it is not a recommendation to buy, sell or hold anything.",
        "We do not label addresses, detect fraud or score risk. Where a result mentions a name or a label, you supplied it.",
        "Check results against the source records, the chain and a qualified professional before you rely on them.",
      ],
    },
    {
      title: "7. Images and documents the APIs generate",
      body: [
        "Some APIs draw images or build documents: PnL cards, charts, money-flow diagrams, token launch cards, invoices, receipts and statements, as PNG, SVG or PDF. They are made only for analytics, research and education, and each carries this notice:",
        DISCLAIMER,
        "You agree that:",
        {
          list: [
            "they are not legal records and not evidence. Do not use them as a legal, tax, accounting, regulatory, audit or compliance document, as proof of payment, ownership, balance, identity or income, or in a court, a dispute, a filing, a loan or an insurance claim;",
            "an invoice, receipt or statement made with the service is a layout of the numbers you sent. We do not check them against any chain, bank or ledger, and they are not issued by us. The issuer named on an invoice is you: you are responsible for its content and for any tax or legal rules that apply to it. An invoice carries a short line saying it was prepared with Snapfzz instead of the longer notice;",
            "you will not remove, hide, crop or change the notice. Accounts with the white-label benefit may remove the Snapfzz mark and add their own footer text; the notice stays;",
            "you remain responsible for any use of what you generate, for its accuracy and for telling the people who see it what it is;",
            "charts, diagrams and cards use our own design. They are not affiliated with, endorsed by or produced by any exchange, data provider, analytics company or blockchain, and their names and marks belong to their owners.",
          ],
        },
      ],
    },
    {
      title: "8. What you send us",
      body: [
        "You must have the right to send the data you send, including names, addresses and amounts that belong to other people. For personal data of other people in your requests, you decide why and how it is processed and we process it for you to run the call.",
        "Do not send secrets or data you may not share. Requests and responses are logged as described in the privacy policy.",
      ],
    },
    {
      title: "9. Acceptable use",
      body: [
        "Use the service lawfully and in good faith. You may not:",
        {
          list: [
            "make or present a generated image or document as a real record, receipt, invoice, statement or trade result of someone else, or to deceive a person, a company, a regulator or a counterparty;",
            "invent or alter trades, profits, balances or token details to promote a token, a scheme or a service, or to take part in market manipulation, fraud, money laundering or the evasion of sanctions;",
            "use the service to attack or probe a system, to bypass rate limits, credits or plan limits, or to resell the APIs as your own service without a written agreement;",
            "send content that is illegal, that infringes someone's rights, or that contains malware;",
            "build a service from the output that is itself a detection, labelling or risk-scoring product (the APIs are functional and give no such data).",
          ],
        },
        "We may limit, suspend or end access to protect the service or other people, and tell you why when we can.",
      ],
      placeholder: "Notice and appeal steps before and after suspension, from counsel",
    },
    {
      title: "10. Third-party data and networks",
      body: [
        "Some calls read blockchain nodes and other providers. Those can be down, slow, wrong or out of sync, and a block may be reorganised. We try to switch between providers but we do not promise any provider's data is complete or correct.",
      ],
    },
    { title: "11. Availability and SLA", placeholder: "Uptime commitments per plan and service credits, from counsel" },
    {
      title: "12. No warranty and limit of liability",
      body: [
        "The service is provided as it is and as available. To the extent the law allows, we give no warranty that it is accurate, complete, error-free, uninterrupted or fit for a particular purpose.",
        "To the extent the law allows, we are not liable for indirect or consequential loss, lost profit, trading or investment loss, tax or regulatory penalties, or loss that comes from using a generated image or document in a way these terms do not allow.",
      ],
      placeholder: "Cap on liability (amount and period), carve-outs the law requires, from counsel",
    },
    {
      title: "13. Your responsibility to us",
      body: ["You will cover our loss and reasonable costs if a claim against us comes from your breach of these terms, from content you sent, or from how you used or showed what the service generated."],
      placeholder: "Scope and limits of this clause, from counsel",
    },
    { title: "14. Ending the agreement", placeholder: "Closing an account, what happens to unused credits, what survives termination, from counsel" },
    { title: "15. Changes to these terms", placeholder: "Notice period and how we tell you, from counsel" },
    { title: "16. Law and disputes", placeholder: "Governing law, courts or arbitration, from counsel" },
    { title: "17. Contact", placeholder: "Legal contact address, from counsel" },
  ],
};

const privacy: LegalDoc = {
  title: "Privacy policy",
  intro: "This explains what Snapfzz collects when you use the site and the APIs, why, and how long we keep it.",
  sections: [
    { title: "1. Who we are", placeholder: "Data controller and contact email, from counsel" },
    {
      title: "2. What we collect",
      body: [
        {
          list: [
            "Account: your email address and sign-in records.",
            "API use: for each call, the API, time, status, credits used, the key or connection that made it, and the channel (HTTP, MCP or CLI).",
            "Request log: a copy of each request and response, with secrets and key-like values removed and each body cut to 32 KB. It shows you the call in your audit log. If you send names, addresses or amounts, they are in this copy; so is the start of a generated image or document.",
            "Billing: plan, credit and payment records. Card details go to our merchant of record, not to us.",
            "Protection: network data such as IP address and a client fingerprint, used to block abuse.",
            "Support: what you send us in feedback and support messages.",
          ],
        },
        "We do not collect private keys, seed phrases or mnemonics, and the service rejects input that looks like one.",
      ],
    },
    {
      title: "3. What the visual and document APIs process",
      body: [
        "Images and PDFs are built from the data in your request, in memory, and returned to you. We do not keep the generated file apart from the request log above, and we do not look up the people or companies named on them.",
        "Every generated image and document carries a notice that it is for analytics, research and education and is not an official record.",
      ],
    },
    {
      title: "4. How we use it",
      body: ["To run the APIs, bill credits, show your usage and logs, keep the service secure, answer you, and fix and improve the service. We do not sell personal data."],
      placeholder: "Purposes and legal bases per region, from counsel",
    },
    {
      title: "5. Who we share it with",
      body: [
        "We use processors to run the service: Cloudflare (hosting, storage and queues), our merchant of record (payments and tax), an email provider (sign-in links and notices) and, for calls that read a chain, blockchain node providers.",
        "A call that reads a chain sends the query it needs (such as an address or a transaction hash) to a node provider: your own node URL if you set one, otherwise a public provider from our directory. Those providers may log it.",
      ],
      placeholder: "Full processor list, locations and transfer terms, from counsel",
    },
    {
      title: "6. How long we keep it",
      body: ["Request logs and the usage index are kept for one year, then deleted. Billing records are kept as long as the law requires. Account data is kept while the account is open."],
      placeholder: "Deletion on account closure, retention of billing and security records, from counsel",
    },
    { title: "7. Your rights", placeholder: "Access, correction, deletion, objection and how to ask, from counsel" },
    { title: "8. Security", body: ["We limit access, sign calls between our services, remove secrets from logs and rate-limit abuse. No system is perfectly safe; tell us if you find a problem."] },
    { title: "9. Changes to this policy", placeholder: "Notice period and how we tell you, from counsel" },
  ],
};

const disclaimer: LegalDoc = {
  title: "Disclaimer and permitted use",
  intro: "The short version of what the images and documents from Snapfzz are, and are not.",
  sections: [
    {
      title: "Permitted use",
      body: [
        "PnL cards, charts, money-flow diagrams, token launch cards, invoices, receipts, statements and the PDFs, PNGs and SVGs of the visual APIs are for analytics, research and education. This notice is printed on every one of them, except that an invoice carries the shorter line \"Prepared with Snapfzz from the details provided by the issuer.\":",
        DISCLAIMER,
      ],
    },
    {
      title: "Not for legal use",
      body: [
        "They are not legal records and not evidence. Do not use them as a legal, tax, accounting, regulatory, audit or compliance document, as proof of payment, ownership, balance, identity or income, or in a court, a dispute, a filing, a loan or an insurance claim.",
        "They show the numbers you sent, laid out. We do not check them against a chain, a bank or a ledger. A receipt or statement made with Snapfzz is not issued by Snapfzz or by anyone named on it. An invoice is issued by the issuer you name on it, not by Snapfzz, and you are responsible for it.",
      ],
    },
    {
      title: "Not advice",
      body: ["Nothing in the service is financial, investment, trading, legal, tax or accounting advice. Check results against source records and ask a qualified professional."],
    },
    {
      title: "Keep the notice",
      body: ["Do not remove, hide, crop or change the notice. The white-label benefit removes the Snapfzz mark and lets you add your own footer text; the notice stays."],
    },
    {
      title: "Names and marks",
      body: ["Charts, diagrams and cards use our own design. They are not affiliated with or endorsed by any exchange, data provider, analytics company or blockchain. Names, logos and marks belong to their owners."],
    },
    {
      title: "More",
      body: ["The full rules are in the terms of service (sections 6 to 9) and the privacy policy."],
    },
  ],
};

export const legalDocs: Record<string, LegalDoc> = { terms, privacy, disclaimer };
export const legalNav: { slug: string; label: string }[] = [
  { slug: "terms", label: "Terms of service" },
  { slug: "privacy", label: "Privacy policy" },
  { slug: "disclaimer", label: "Disclaimer and permitted use" },
];
