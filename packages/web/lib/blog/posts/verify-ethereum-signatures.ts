import { h2, json, ol, p, pick, table, ul } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const mail = vec("evm.sig.verify", "eip712-mail-example");
const wallet = vec("evm.sig.verify", "chain-1271-wallet-accepts-its-owner");
const other = vec("evm.sig.verify", "personal-message-other-address");
const td = mail.input.typed_data as { primaryType: string; domain: Record<string, unknown>; message: Record<string, unknown> };

export const post: Post = {
  slug: "verify-ethereum-signatures",
  title: "Verify signatures: EIP-191, EIP-712 and EIP-1271",
  description: "Check who signed a message, typed data or digest, including contract wallets, with evm.sig.verify. What it supports and what it does not. Tested examples.",
  summary:
    "evm.sig.verify recovers the signer of an EIP-191 message, EIP-712 typed data or a raw 32-byte digest, and compares it with an expected address. With a network it also asks contract wallets through EIP-1271. ERC-6492 is not supported.",
  date: "2026-11-24",
  category: "Guides",
  tags: ["evm.sig.verify", "EIP-191", "EIP-712", "EIP-1271", "signatures"],
  related: ["the-evm-networks-snapfzz-supports", "why-every-api-returns-unsigned-transactions", "decode-an-evm-transaction"],
  sources: [
    { title: "EIP-191: signed data standard", url: "https://eips.ethereum.org/EIPS/eip-191" },
    { title: "EIP-712: typed structured data hashing and signing", url: "https://eips.ethereum.org/EIPS/eip-712" },
    { title: "EIP-1271: standard signature validation method for contracts", url: "https://eips.ethereum.org/EIPS/eip-1271" },
    { title: "EIP-2098: compact signature representation", url: "https://eips.ethereum.org/EIPS/eip-2098" },
    { title: "EIP-55: mixed-case checksum address encoding", url: "https://eips.ethereum.org/EIPS/eip-55" },
    { title: "Snapfzz API reference: evm.sig.verify", url: "/docs/api/evm.sig.verify" },
  ],
  body: [
    h2("What can evm.sig.verify check?"),
    p("The API answers one question: did this address sign this data? You choose what was signed with `kind`:"),
    table(
      ["`kind`", "What was signed", "Standard"],
      ["`personal_message`", "Text, prefixed with `\\x19Ethereum Signed Message:\\n` and its length", "EIP-191, `personal_sign`"],
      ["`typed_data`", "A structured object with `types`, `primaryType`, `domain` and `message`", "EIP-712, `eth_signTypedData_v4`"],
      ["`hash`", "A 32-byte digest, signed as it is", "Raw ECDSA over a digest"],
    ),
    p("It accepts signatures of 65 bytes (`r`, `s` and `v`, with v as 0, 1, 27 or 28) and of 64 bytes in the compact form of [EIP-2098](https://eips.ethereum.org/EIPS/eip-2098)."),
    h2("How does it verify typed data?"),
    p("For EIP-712 the signed digest is `keccak256(0x1901 ‖ domainSeparator ‖ hashStruct(message))`. The API builds that digest from the object you send, recovers the signer and compares it. This is the Ether Mail example from the EIP itself:"),
    json(
      { kind: mail.input.kind, address: mail.input.address, signature: mail.input.signature, typed_data: { primaryType: td.primaryType, domain: td.domain, message: td.message, types: "{ EIP712Domain, Mail, Person }" } },
      "Request (type definitions shortened)",
    ),
    json(mail.output, "Response"),
    p("The `hash` in the response is the digest that was signed. Its value, `0xbe609aee…`, is the signing hash the EIP publishes for this example, which is why it is one of our golden vectors."),
    h2("What does a mismatch look like?"),
    p("If you send an `address` and the signature recovers to someone else, the call succeeds and says `valid: false`. It tells you who did sign:"),
    json(pick(other.output, ["valid", "signer", "scheme", "summary"]), "Response for the wrong address"),
    p("If you leave `address` out, the API reports the recovered signer and `valid: true` when a signer could be recovered. A signature that does not recover at all is an error, `evm.invalid_signature`, and costs nothing."),
    h2("How are contract wallets checked?"),
    p("A smart contract wallet has no private key, so there is nothing to recover. [EIP-1271](https://eips.ethereum.org/EIPS/eip-1271) defines `isValidSignature(bytes32,bytes)` on the wallet. It returns the magic value `0x1626ba7e` when it accepts the signature."),
    p("Send `network`, for example `evm:1`, and the order is this:"),
    ol(
      "The API recovers a signer from the signature and compares it with `address`. A match returns `scheme: \"ecrecover\"`.",
      "If that does not match and `network` is set, it calls `isValidSignature` on `address` through a node. Any answer other than the magic value, including a revert, is `valid: false` with `scheme: \"eip1271\"`.",
      "A node that does not answer is an error, not an invalid signature.",
    ),
    json(wallet.input, "Request"),
    json(wallet.output, "Response"),
    p("For contract wallets the signature may have any length. The golden vectors for this path use recorded node answers, so the tests do not depend on a live node."),
    h2("What is not supported?"),
    ul(
      "ERC-6492, which wraps signatures from contract wallets that are not deployed yet. A counterfactual wallet has no code, so the EIP-1271 call returns no magic value and the result is `valid: false`.",
      "Signatures from other curves or chains. This is EVM `secp256k1` ECDSA plus EIP-1271.",
    ),
    h2("Is it safe to send a signature?"),
    p("Yes. A signature is public data. The API refuses inputs that look like secrets: a 32-byte value in the `signature` field is the size of a private key, and message text shaped like a recovery phrase is rejected with `evm.forbidden_secret`. See [why every API returns unsigned transactions](/blog/why-every-api-returns-unsigned-transactions)."),
    h2("Does it need a node?"),
    p("Only for EIP-1271, and only when you send `network`. The accepted values are listed in [the EVM networks Snapfzz supports](/blog/the-evm-networks-snapfzz-supports). Any other value is an input error. Each call is an instant-tier call."),
    h2("Why does the same text have different hashes?"),
    p("Because each scheme signs a different digest. A `personal_message` is hashed after the `\\x19Ethereum Signed Message:\\n` prefix and its length, which stops a signed message from being usable as a transaction. Typed data is hashed with the EIP-712 domain, so a signature for one contract and chain is not valid for another. A `hash` is taken as is. The response always returns the `hash` it checked, so you can compare it with what your wallet signed."),
    h2("Which signature formats are accepted?"),
    p("65 bytes as `r`, `s` and `v`, where `v` may be 0, 1, 27 or 28, and 64 bytes in the EIP-2098 compact form. Anything else must recover to a public key or the call fails with `evm.invalid_signature`, except for contract wallets, where any length is passed to the wallet when `network` is set."),
  ],
};
