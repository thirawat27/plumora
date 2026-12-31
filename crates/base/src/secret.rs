//! Passwords, as long as they are here.

/// Writes over a password that is not needed any more.
pub fn forget(secret: String) {
    let mut bytes = secret.into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}
