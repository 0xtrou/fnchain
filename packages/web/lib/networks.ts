// EVM networks the chain Worker accepts, as <chain>:<id>. One list for the site; tests/networks.test.ts
// parses packages/shared/core/src/networks.rs and fails when the two differ.
export type EvmNetwork = { id: number; name: string; testnet: boolean };

export const evmNetworks: EvmNetwork[] = [
  { id: 1, name: "Ethereum", testnet: false },
  { id: 10, name: "OP Mainnet", testnet: false },
  { id: 56, name: "BNB Smart Chain", testnet: false },
  { id: 100, name: "Gnosis", testnet: false },
  { id: 137, name: "Polygon PoS", testnet: false },
  { id: 324, name: "ZKsync Era", testnet: false },
  { id: 8453, name: "Base", testnet: false },
  { id: 42161, name: "Arbitrum One", testnet: false },
  { id: 43114, name: "Avalanche C-Chain", testnet: false },
  { id: 59144, name: "Linea", testnet: false },
  { id: 81457, name: "Blast", testnet: false },
  { id: 534352, name: "Scroll", testnet: false },
  { id: 11155111, name: "Sepolia", testnet: true },
  { id: 84532, name: "Base Sepolia", testnet: true },
  { id: 421614, name: "Arbitrum Sepolia", testnet: true },
];

export const evmMainnets = evmNetworks.filter((n) => !n.testnet);
export const evmTestnets = evmNetworks.filter((n) => n.testnet);

/** The identifier an API takes in its `network` field, such as `evm:8453`. */
export const networkKey = (n: EvmNetwork): string => `evm:${n.id}`;
