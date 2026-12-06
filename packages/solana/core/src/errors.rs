//! Solana domain error codes (ADR-020).

snapfzz_shared_core::errors! {
    /// Domain: solana
    INVALID_MINT = "solana.invalid_mint", InvalidInput, retryable: false, since: "0.1.0",
        title: "Mint address is not valid",
        description: "A Solana address is 32 bytes written in base58, 32 to 44 characters. The text is not valid base58 or decodes to another length.",
        fix: "Copy the mint address from the launch transaction or an explorer, without spaces.";
    INVALID_NUMBER = "solana.invalid_number", InvalidInput, retryable: false, since: "0.1.0",
        title: "Number is not a plain decimal",
        description: "Supply, liquidity and valuation are decimal strings such as \"1000000000\" or \"85.0\". Exponents, separators, signs and values with more than 18 decimals are rejected.",
        fix: "Send the number as a plain decimal string. The `field` property names the field.";
    INVALID_OPTION = "solana.invalid_option", InvalidInput, retryable: false, since: "0.1.0",
        title: "A render option is out of range",
        description: "An option such as scale, a percentage or a text length is outside its allowed range.",
        fix: "Use scale 1 or 2, percentages from 0 to 100 and short text. The `field` property names the option.";
    MINT_NOT_FOUND = "solana.mint_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Mint account not found",
        description: "No SPL Token or Token-2022 mint exists at this address on mainnet, so supply and authorities could not be read.",
        fix: "Check the address. A token launched seconds ago may need a moment to be visible; retry, or send supply and both authority flags yourself.";
    RENDER_FAILED = "solana.render_failed", Internal, retryable: false, since: "0.1.0",
        title: "Image could not be rendered",
        description: "The renderer rejected the image. This is a fault on our side and no credits are used.",
        fix: "Retry once. If it fails again, send the request id to support.";
}
