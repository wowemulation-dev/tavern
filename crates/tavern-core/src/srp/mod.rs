// SPDX-License-Identifier: AGPL-3.0-only

//! Battle.net web-login SRP6a (`BnetSRP6v2<SHA256>`), server side.
//!
//! This is a pure-Rust implementation of the modern Battle.net password proof,
//! matching TrinityCore's `BnetSRP6v2` byte-for-byte (see `docs/srp.md`). It is
//! distinct from the legacy 256-bit/SHA-1 realm-auth SRP used by 3.3.5a-era
//! clients.
//!
//! The server stores `(salt, verifier, iterations, version)` and never the
//! password. On login it generates a private ephemeral `b`, publishes
//! `B = (g^b + v*k) mod N`, then verifies the client's evidence `M1` against
//! its own recomputation.
//!
//! # References
//!
//! - TrinityCore `src/common/Cryptography/Authentication/SRP6.{h,cpp}`,
//!   `BnetSRP6v2<SHA256>`.
//! - TrinityCore `src/server/bnetserver/REST/LoginRESTService.cpp`,
//!   `/bnetserver/login/srp/` challenge.
//! - Captured `account.battle.net` `srp6a-routines.worker.js`.

pub mod encoding;
mod groups;
mod kdf;

pub use encoding::srp_username;
pub use groups::Group;
pub use kdf::ITERATIONS;

use num_bigint::BigInt;
use num_traits::Zero;
use rand::Rng;
use sha2::{Digest, Sha256};

pub(crate) use encoding::{pad_be_fixed, signed_be, unsigned_be, FIELD_WIDTH};

/// A fresh random salt (32 bytes).
pub fn generate_salt() -> [u8; 32] {
    rand::random()
}

/// Compute the SRP6a verifier `v = g^x mod N` for registration.
///
/// `login` is the account email. The password is used as supplied (BnetSRP6v2
/// is case-sensitive). The returned verifier is stored alongside the salt and
/// iteration count; it is the only credential material the server keeps.
pub fn compute_verifier(
    group: &Group,
    login: &str,
    password: &str,
    salt: &[u8],
    iterations: u32,
) -> BigInt {
    let srp_user = srp_username(login);
    let n_minus_one = &group.n - BigInt::from(1u32);
    let x = kdf::compute_x(&srp_user, password, salt, iterations, &n_minus_one);
    group.g.modpow(&x, &group.n)
}

/// An SRP6a server session, single-use.
///
/// Construct it with the stored verifier to obtain the server public ephemeral
/// [`ServerSession::public_b`], then call [`ServerSession::verify`] with the
/// client's `A` and `M1`. A session verifies at most once.
pub struct ServerSession {
    group: Group,
    v: BigInt,
    b: BigInt,
    pub_b: BigInt,
    used: bool,
}

impl ServerSession {
    /// Create a session with a caller-supplied private ephemeral `b`.
    ///
    /// For production logins prefer [`ServerSession::new`], which draws `b`
    /// from an RNG. This constructor exists for deterministic golden-vector
    /// tests.
    pub fn with_private_b(group: &Group, verifier: &BigInt, b: BigInt) -> Self {
        let n_minus_one = &group.n - BigInt::from(1u32);
        let k = multiplier(group);
        // B = (g^b + v*k) mod N
        let g_b = group.g.modpow(&b, &group.n);
        let pub_b = (g_b + &k * verifier) % &group.n;
        let _ = n_minus_one; // b is assumed already reduced by the caller
        Self {
            group: group.clone(),
            v: verifier.clone(),
            b,
            pub_b,
            used: false,
        }
    }

    /// Create a session with a cryptographically random private ephemeral `b`,
    /// uniform in `[0, N - 2]`.
    pub fn new(group: &Group, verifier: &BigInt, rng: &mut impl Rng) -> Self {
        let n_minus_one = &group.n - BigInt::from(1u32);
        let b = gen_below(rng, &n_minus_one);
        Self::with_private_b(group, verifier, b)
    }

    /// The server public ephemeral `B`, to send in the `/login/srp` challenge.
    pub fn public_b(&self) -> &BigInt {
        &self.pub_b
    }

    /// Verify the client's evidence `M1` against `A`. On success returns the
    /// shared secret `S`; on failure (bad proof, `A mod N == 0`, `u mod N ==
    /// 0`, or a reused session) returns `None`.
    pub fn verify(&mut self, a: &BigInt, client_m1: &BigInt) -> Option<BigInt> {
        if self.used {
            return None;
        }
        self.used = true;

        let n = &self.group.n;

        // Reject degenerate values.
        if (a % n).is_zero() {
            return None;
        }
        let u = scrambling_parameter(&self.group, a, &self.pub_b);
        if (&u % n).is_zero() {
            return None;
        }

        // S = (A * v^u)^b mod N
        let v_u = self.v.modpow(&u, n);
        let base = (a * v_u) % n;
        let s = base.modpow(&self.b, n);

        // M1 = SHA256( signed_be(A) || signed_be(B) || signed_be(S) )
        let mut hasher = Sha256::new();
        hasher.update(signed_be(a));
        hasher.update(signed_be(&self.pub_b));
        hasher.update(signed_be(&s));
        let our_m1 = unsigned_be(&hasher.finalize());

        if &our_m1 == client_m1 {
            Some(s)
        } else {
            None
        }
    }

    /// Compute the server evidence `M2 = SHA256( signed_be(A) || signed_be(M1)
    /// || signed_be(S) )`, returned to the client so it can authenticate the
    /// server.
    pub fn server_evidence(a: &BigInt, m1: &BigInt, s: &BigInt) -> BigInt {
        let mut hasher = Sha256::new();
        hasher.update(signed_be(a));
        hasher.update(signed_be(m1));
        hasher.update(signed_be(s));
        unsigned_be(&hasher.finalize())
    }
}

/// `k = SHA256( pad256(N) || pad256(g) )`, the SRP-6a multiplier.
fn multiplier(group: &Group) -> BigInt {
    let mut hasher = Sha256::new();
    hasher.update(pad_be_fixed(&group.n, FIELD_WIDTH));
    hasher.update(pad_be_fixed(&group.g, FIELD_WIDTH));
    unsigned_be(&hasher.finalize())
}

/// `u = SHA256( pad256(A) || pad256(B) )`, the scrambling parameter.
fn scrambling_parameter(group: &Group, a: &BigInt, b: &BigInt) -> BigInt {
    let _ = group;
    let mut hasher = Sha256::new();
    hasher.update(pad_be_fixed(a, FIELD_WIDTH));
    hasher.update(pad_be_fixed(b, FIELD_WIDTH));
    unsigned_be(&hasher.finalize())
}

/// Uniform random BigInt in `[0, bound)` via rejection sampling on random
/// bytes. Avoids the `RandBigInt` trait so the build stays hermetic.
fn gen_below(rng: &mut impl Rng, bound: &BigInt) -> BigInt {
    use num_bigint::Sign;
    let bits = bound.bits() as usize;
    let byte_len = bits.div_ceil(8);
    loop {
        let mut bytes = vec![0u8; byte_len];
        rng.fill_bytes(&mut bytes);
        let candidate = BigInt::from_bytes_be(Sign::Plus, &bytes);
        if candidate < *bound {
            return candidate;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGIN: &str = "player@example.com";
    const PASSWORD: &str = "correct horse battery staple";
    const ITER: u32 = ITERATIONS;

    fn group() -> Group {
        Group::battle_net_v2()
    }

    /// Client-side SRP computation (an independent code path from the server).
    /// Used by the round-trip test to produce `A`, `S`, and `M1`.
    struct Client {
        group: Group,
        a: BigInt,
        big_a: BigInt,
    }

    impl Client {
        fn new(group: &Group, a: BigInt) -> Self {
            let big_a = group.g.modpow(&a, &group.n);
            Self {
                group: group.clone(),
                a,
                big_a,
            }
        }

        fn derive(
            &self,
            password: &str,
            salt: &[u8],
            public_b: &BigInt,
        ) -> (BigInt, BigInt, BigInt) {
            let n = &self.group.n;
            let n_minus_one = n - BigInt::from(1u32);

            let srp_user = srp_username(LOGIN);
            let x = kdf::compute_x(&srp_user, password, salt, ITER, &n_minus_one);

            let k = {
                let mut h = Sha256::new();
                h.update(pad_be_fixed(n, FIELD_WIDTH));
                h.update(pad_be_fixed(&self.group.g, FIELD_WIDTH));
                unsigned_be(&h.finalize())
            };
            let u = {
                let mut h = Sha256::new();
                h.update(pad_be_fixed(&self.big_a, FIELD_WIDTH));
                h.update(pad_be_fixed(public_b, FIELD_WIDTH));
                unsigned_be(&h.finalize())
            };

            // S = (B - k * g^x) ^ (a + u * x) mod N
            let g_x = self.group.g.modpow(&x, n);
            let mut base = public_b - (&k * &g_x);
            base %= n;
            if base.sign() == num_bigint::Sign::Minus {
                base += n;
            }
            let exp = &self.a + &u * &x;
            let s = base.modpow(&exp, n);

            // M1 = SHA256( signed_be(A) || signed_be(B) || signed_be(S) )
            let mut h = Sha256::new();
            h.update(signed_be(&self.big_a));
            h.update(signed_be(public_b));
            h.update(signed_be(&s));
            let m1 = unsigned_be(&h.finalize());
            (self.big_a.clone(), m1, s)
        }
    }

    #[test]
    fn register_then_login_succeeds() {
        let group = group();
        let salt = generate_salt();
        let v = compute_verifier(&group, LOGIN, PASSWORD, &salt, ITER);

        // Fixed private values for determinism in this test.
        let mut session = ServerSession::with_private_b(&group, &v, BigInt::from(123_456_789u32));
        let public_b = session.public_b().clone();

        let client = Client::new(&group, BigInt::from(987_654_321u32));
        let (big_a, m1, client_s) = client.derive(PASSWORD, &salt, &public_b);

        let server_s = session
            .verify(&big_a, &m1)
            .expect("correct password must verify");

        // The client and server independently arrive at the same shared
        // secret: the core SRP invariant.
        assert_eq!(server_s, client_s, "shared secrets must agree");
        assert!(!server_s.is_zero());
    }

    #[test]
    fn wrong_password_is_rejected() {
        let group = group();
        let salt = generate_salt();
        let v = compute_verifier(&group, LOGIN, PASSWORD, &salt, ITER);

        let server_b = BigInt::from(42u32);
        let mut session = ServerSession::with_private_b(&group, &v, server_b);
        let public_b = session.public_b().clone();

        // Client derives a proof with the WRONG password.
        let client = Client::new(&group, BigInt::from(7u32));
        let (big_a, m1, _s) = client.derive("totally wrong password", &salt, &public_b);

        assert!(
            session.verify(&big_a, &m1).is_none(),
            "wrong password must not verify"
        );
    }

    #[test]
    fn degenerate_a_is_rejected() {
        let group = group();
        let salt = generate_salt();
        let v = compute_verifier(&group, LOGIN, PASSWORD, &salt, ITER);
        let mut session = ServerSession::with_private_b(&group, &v, BigInt::from(1u32));

        // A == 0 (mod N) and A == N must both be rejected.
        let m1 = BigInt::from(0u32);
        assert!(session.verify(&BigInt::from(0u32), &m1).is_none());
        // Note: session is single-use; after the first verify it refuses again.
        let mut session2 = ServerSession::with_private_b(&group, &v, BigInt::from(1u32));
        assert!(session2.verify(&group.n, &m1).is_none());
    }

    #[test]
    fn session_is_single_use() {
        let group = group();
        let salt = generate_salt();
        let v = compute_verifier(&group, LOGIN, PASSWORD, &salt, ITER);
        let server_b = BigInt::from(5u32);
        let client_a = BigInt::from(6u32);

        let mut session = ServerSession::with_private_b(&group, &v, server_b);
        let public_b = session.public_b().clone();
        let client = Client::new(&group, client_a);
        let (big_a, m1, _s) = client.derive(PASSWORD, &salt, &public_b);

        assert!(
            session.verify(&big_a, &m1).is_some(),
            "first verify succeeds"
        );
        // Replaying the same proof must fail: the session is consumed.
        assert!(
            session.verify(&big_a, &m1).is_none(),
            "a session must verify at most once"
        );
    }

    #[test]
    fn random_b_round_trip() {
        // Same as the success path but with a cryptographically random b.
        let group = group();
        let salt = generate_salt();
        let v = compute_verifier(&group, LOGIN, PASSWORD, &salt, ITER);

        let mut rng = rand::thread_rng();
        let mut session = ServerSession::new(&group, &v, &mut rng);
        let public_b = session.public_b().clone();

        let client = Client::new(
            &group,
            gen_below(&mut rng, &(&group.n - BigInt::from(1u32))),
        );
        let (big_a, m1, _s) = client.derive(PASSWORD, &salt, &public_b);
        assert!(session.verify(&big_a, &m1).is_some());
    }

    /// Cross-language golden vector: Rust (RustCrypto) must agree with an
    /// independent Python reimplementation (OpenSSL via `hashlib`) and the
    /// documented TrinityCore algorithm, for identical fixed inputs. Values
    /// generated by `dev/srp_oracle.py`.
    #[test]
    fn golden_vector_matches_python_oracle() {
        let group = group();

        let salt: [u8; 32] = core::array::from_fn(|i| i as u8);
        let server_b = BigInt::parse_bytes(b"1111111111111111", 16).unwrap();
        let client_a = BigInt::parse_bytes(b"2222222222222222", 16).unwrap();

        let expected_v = BigInt::parse_bytes(
            b"3c38f67d9bdb5916aae790a2d4875b53ef715923e9a35fa641ec28c040b8c0cc0ae815d0e24795376f6f7d67b2df6db5950919f0450f8d330d38ce1d7fb7934e20d493c311866ec8353536e2284d074025b8b1758139bf49bf5d8879f9c7ad7c620f519e0d3ccadb04ffbbfa1b5a48729b1d3a11d53dc301e5b4843aba74c5a7ca6ef6597155778b473b25b998d940aed00cc9c88d0b3c3102ad343353ae2fab4af3f146e719a883d7a42d7130e4234c1eac60d7677160c496d141597a6f085ab554135c6c1ca81403c04e1a0fe355701106c19ad28761b9aab98d906569fbbc5e419b82efd5752e1325e329cc797b16368889cb20713eaf6e25e45a645aec04",
            16,
        ).unwrap();
        let expected_b = BigInt::parse_bytes(
            b"90bb2b3f0ce08f4ec68effd1771ec813b9dd71f56f3f00f414839802c26ef308a2ba7b0f8766a49cc24c20881fb8d8d58fec036c57851f7c9fab3852c0559a832a39ac23242345bc15560b58259377bf2f4c4ba3c242c2c4339b3d30235428356c182f7d1756090261037d62057da3c51f07125037c9af4ac84366bdf56da7ce072339acd4edb780f2787676323460df6b81a2f6dec2d0beca662e2db61aaf0d05c52efdaa49686296a7410b4b1ac41024c5f775b85cc6353fb6e8e88312f95861d30a30736587b9bac07c7ec58255a1b365f4bae9223ddc4a34360f4118255dccfe6f9210a1554be6fa487361656ca815628616450a27e31f67eed8dfc8015b",
            16,
        ).unwrap();
        let expected_a = BigInt::parse_bytes(
            b"65846fe086cfd42fb66ab61aab9b64197e12a573ee72c85faedbf11f0936067783d53bbe4a50324a400fa41f21afc8b2dd163451afb698468e8a441f32f8f3846f927749a7cba3dec69a104b2822b5a2580738acbc02942018b2bf1f1dac28d825b155bd201aa6928a50c5b736633ce6763aa30728c0637facc404d15ad518f7dff4c1cfa530ce829f04a4b276cf5980c88d7f5f1182c2accb79bfd8c3d2f089a57efb5789a8fec0c6382fb5213ef3b42ded5e87acc36fef01889600c8ab649e31fea37568342a8c0e5251e4f707f52e6dc2d22c570d1c690189dd464004b672ba8f0c8d38638cb15ea1d1a2929af89ce64e1a409b2877ef7aa3795b11f0f0bf",
            16,
        ).unwrap();
        let expected_s = BigInt::parse_bytes(
            b"2a70667fbe0f8cee11115788ce2e16abcf719f1ed180487846020d75ef20fb78775fcc2dd02aeaea00a353030950fdeb84b1439b1eef286c7018a0ee04e83e403fc693b25a3bc32825f807d5046024e60e1cd1872563746b7e5020cbb64b6d524af48e14129fa3db115511b02b74027f81caf5f84a41161a83129e6a94a1a420e688b1eee22715680f313d1a4cc74d41b52b656581613c0958bb3daaadd547ab660605865151e35f6298bb7c76adfe3a52f4eee48a2e17e038555cceebb752cef6d47e81b69bb79e3366e49fdd6ee9184b7371609e29f6f35b56de8b96f24ce06b5043b0653918a814cfe40e0a8c5b3a2b76f56c4f4374f2a53e3bf28a687fca",
            16,
        ).unwrap();
        let expected_m1 = BigInt::parse_bytes(
            b"5d4dbc75be4c0d069e34d27e571d92e750bef524772838db5190161e31969ac2",
            16,
        )
        .unwrap();

        // Verifier.
        let v = compute_verifier(&group, LOGIN, PASSWORD, &salt, ITER);
        assert_eq!(v, expected_v, "verifier must match the Python oracle");

        // Server public B.
        let mut session = ServerSession::with_private_b(&group, &v, server_b);
        assert_eq!(session.public_b(), &expected_b, "B must match the oracle");

        // Client A and M1 via the independent client path.
        let client = Client::new(&group, client_a);
        let (big_a, m1, client_s) = client.derive(PASSWORD, &salt, session.public_b());
        assert_eq!(big_a, expected_a, "A must match the oracle");
        assert_eq!(m1, expected_m1, "M1 must match the oracle");

        // Server verifies and yields the same shared secret.
        let server_s = session
            .verify(&big_a, &m1)
            .expect("golden M1 must verify on the server");
        assert_eq!(server_s, expected_s, "S must match the oracle");
        assert_eq!(server_s, client_s, "client and server shared secrets agree");
    }
}
