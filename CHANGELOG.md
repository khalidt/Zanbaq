# Changelog

## v4.2.0

### Enhanced
- Optional encryption for Dataprints: lock a Dataprint with a password, with keys, or both. It works in every look, as SVG, and for Deep Dataprints of any size.
- Seven ciphers to choose from: XChaCha20-Poly1305 (default), AES-256-GCM, ChaCha20-Poly1305, AES-256-GCM-SIV, AES-256-OCB3, Deoxys-II-256 and Ascon-AEAD128.
- Keys window (the key button in the top bar) to make key pairs, share public keys, add contacts and back up keys with a password.
- Recover from Fileprint unlocks an encrypted Dataprint with a matching key at once, or asks for its password.
- Command line: `zanbaq encode --encrypt`, `--password`, `--to KEY` and `--cipher`, the new `zanbaq keys` command, and `zanbaq decode` unlocking encrypted pictures.

### Security
- Data is encrypted in 64 KiB blocks that are each authenticated and bound to the header, so any change, cut or reordering is refused.
- Passwords are stretched with Argon2id (64 MiB, 3 passes). Keys are hybrid post-quantum: X25519 with ML-KEM-768 (NIST FIPS 203), combined with HKDF-SHA-256.
- An encrypted Dataprint shows nothing about the item on the outside: no name, no hash and no size. Its default file name doesn't give the item away either.

### Fixed
- The app no longer closes when an open or save window is expanded or resized on macOS. Open and save windows now appear as sheets on the app's window, and one click opens them.

### Changed
- Save windows scroll when they are taller than the screen.
