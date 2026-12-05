//! wasm32 has no default randomness backend for `getrandom` 0.2, which the
//! RSA and P-256 crates link. This crate never asks for randomness: RFC 6979
//! signing is deterministic and public-key verification needs none.

fn refuse(_buf: &mut [u8]) -> Result<(), getrandom_02::Error> {
    Err(getrandom_02::Error::UNSUPPORTED)
}
getrandom_02::register_custom_getrandom!(refuse);
