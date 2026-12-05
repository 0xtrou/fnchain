# MEM-002 · Uniswap v4 hook salts need no GPU

- Date: 2026-12-03.
- Hook addresses must match permission flags in the low 14 bits only.
- A salt for the flags alone takes about 16k attempts on average, which is cheap on a CPU.
- A GPU is needed only when the flags are combined with leading zeros or a vanity pattern.
- Related: catalog `evm.uniswap-v4.hook-salt`.
