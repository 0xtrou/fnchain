import { h2, json, p, table, ul } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const dog = vec("evm.codec.rlp-ssz", "encode-dog");
const list = vec("evm.codec.rlp-ssz", "encode-cat-dog-list");
const int = vec("evm.codec.rlp-ssz", "encode-integer-1024");
const nest = vec("evm.codec.rlp-ssz", "encode-set-theoretic-three");
const dec = vec("evm.codec.rlp-ssz", "decode-list");

export const post: Post = {
  slug: "rlp-explained",
  title: "RLP explained: encode and decode",
  description: "How Ethereum's RLP encoding works, with byte-level examples, and how to encode and decode it through the API. SSZ is not live yet. Tested examples.",
  summary:
    "RLP encodes byte strings and nested lists with a length prefix. evm.codec.rlp-ssz encodes JSON to RLP and decodes canonical RLP back, and rejects truncated, non-canonical or trailing data. Only RLP is live today. SSZ is announced and not available.",
  date: "2026-11-22",
  category: "Guides",
  tags: ["evm.codec.rlp-ssz", "RLP", "encoding"],
  related: ["decode-an-evm-transaction", "abi-encode-calldata"],
  sources: [
    { title: "ethereum.org: recursive-length prefix (RLP)", url: "https://ethereum.org/developers/docs/data-structures-and-encoding/rlp/" },
    { title: "Ethereum yellow paper, appendix B", url: "https://ethereum.github.io/yellowpaper/paper.pdf" },
    { title: "Snapfzz API reference: evm.codec.rlp-ssz", url: "/docs/api/evm.codec.rlp-ssz" },
  ],
  body: [
    h2("What is RLP?"),
    p("Recursive length prefix, or RLP, is the serialization format Ethereum uses for transactions and many other execution-layer structures. It has only two kinds of item: a byte string and a list of items. Everything else, such as integers, is a convention on top of byte strings."),
    h2("How are items encoded?"),
    table(
      ["Item", "Encoding"],
      ["A single byte below 0x80", "The byte itself"],
      ["A byte string of 0 to 55 bytes", "0x80 plus the length, then the bytes"],
      ["A longer byte string", "0xb7 plus the length of the length, the length, then the bytes"],
      ["A list whose payload is 0 to 55 bytes", "0xc0 plus the payload length, then the encoded items"],
      ["A longer list", "0xf7 plus the length of the length, the length, then the payload"],
    ),
    p("These are the rules in the [ethereum.org RLP page](https://ethereum.org/developers/docs/data-structures-and-encoding/rlp/) and in appendix B of the yellow paper."),
    h2("What do real encodings look like?"),
    p("The string `dog` is the three bytes `0x646f67`. It is shorter than 56 bytes, so it gets the prefix `0x83`, which is 0x80 plus 3:"),
    json({ request: dog.input, response: dog.output }, "evm.codec.rlp-ssz"),
    p("A list of `cat` and `dog` has a payload of 8 bytes, two items of 4 bytes each, so the list prefix is `0xc8`:"),
    json({ request: list.input, response: list.output }),
    p("Integers are unsigned, big-endian with no leading zeros, and zero is the empty string. 1024 is `0x0400`, which is two bytes, so the prefix is `0x82`:"),
    json({ request: int.input, response: int.output }),
    p("Lists nest. The set-theoretic representation of three, the list `[ [], [[]], [ [], [[]] ] ]`, encodes to eight bytes:"),
    json({ request: nest.input, response: nest.output }),
    h2("How do I decode?"),
    p("Send `action: \"decode\"` and the bytes as `data`. The result is JSON where byte strings are `0x` hex and lists are arrays:"),
    json({ request: dec.input, response: dec.output }),
    p("One thing to know: RLP does not mark integers. Decoding `0x820400` gives the byte string `0x0400`, and you decide it means 1024."),
    h2("What does the decoder reject?"),
    p("The decoder accepts only canonical RLP. It fails with `evm.rlp_decode_failed` on:"),
    ul(
      "Truncated data, where the prefix promises more bytes than there are.",
      "Non-canonical forms, for example a single byte below 0x80 that carries a length prefix.",
      "Bytes left over after the item.",
    ),
    p("Being strict matters. If two different byte strings could decode to the same value, a hash over the bytes would not identify the value. Canonical encoding is what keeps that identity."),
    h2("What about SSZ?"),
    p("The route `/v1/evm/codec/ssz` and the `format: \"ssz\"` value are reserved, and the API says so: SSZ is not live, and a request for it returns the error `api_not_available`. SSZ is the serialization used on the consensus layer. We will list it here when it has a released version and its own vectors."),
    h2("Where does RLP show up?"),
    p("Transactions on the execution layer are RLP-encoded. Typed transactions are a type byte followed by an RLP payload. If you only want to read a transaction, use [`evm.tx.decode`](/blog/decode-an-evm-transaction), which already handles the RLP and the signature. Use this API when you work with a structure that has no dedicated decoder."),
    p("Each call is an instant-tier call and a failed call is free."),
    h2("How does a transaction use RLP?"),
    p("A legacy transaction is one RLP list of its fields: nonce, gas price, gas limit, recipient, value, data, and the signature values. Typed transactions put a type byte in front of an RLP payload. You can see it in the EIP-155 example transaction, which starts `0xf86c098504a817c800825208`:"),
    ul(
      "`f8 6c`: a list whose payload is longer than 55 bytes. `f8` is 0xf7 plus 1, so one length byte follows, and `6c` is 108.",
      "`09`: the nonce, 9, as a single byte below 0x80.",
      "`85 04a817c800`: a 5-byte string, the gas price of 20,000,000,000 wei.",
      "`82 5208`: a 2-byte string, the gas limit of 21,000.",
    ),
  ],
};
