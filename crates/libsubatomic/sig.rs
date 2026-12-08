use pgp::composed::Deserializable;
use rpm::signature::Signing;

#[derive(Clone)]
pub struct Mgr {
    private: pgp::composed::SignedSecretKey,
}

impl std::fmt::Debug for Mgr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mgr").field("private", &"<private key redacted>").finish()
    }
}

/// The default `key_type`.
///
/// Note that changes to this value are not regarded as breaking.
pub const OMAKASE_KEYTYPE: pgp::composed::KeyType = pgp::composed::KeyType::MlDsa65Ed25519;

#[derive(Clone, Debug)]
pub struct GenerateConfig {
    pub user_id: std::string::String,
    pub key_type: pgp::composed::KeyType = OMAKASE_KEYTYPE,

    /// Force struct constructions to use the `MyStruct { fields, .. }` notation.
    #[expect(private_interfaces)]
    pub non_exhaustive: crate::NonExhaustive = crate::NonExhaustive,
}

impl Mgr {
    /// Create a new private key.
    ///
    /// # Panics
    /// We expect this function to always work. [`pgp`] did not exactly document when this will fail.
    ///
    /// # Examples
    /// ```
    /// const USERID: &str = "RPM Fission <nuclearfission-buildsys@example.com>";
    /// let mgr = libsubatomic::sig::Mgr::new(String::from(USERID));
    /// println!("{}", mgr.to_armor());
    /// ```
    #[must_use]
    pub fn new(user_id: std::string::String) -> Self {
        Self::generate_with(GenerateConfig { user_id, .. })
    }

    /// # Panics
    /// Panics if `cfg` can't produce valid key params or key generation fails.
    #[must_use]
    pub fn generate_with(cfg: GenerateConfig) -> Self {
        Self {
            private: pgp::composed::SecretKeyParamsBuilder::default()
                .version(pgp::types::KeyVersion::V6) // required by MlDsa65Ed25519
                .key_type(cfg.key_type)
                .can_certify(true)
                .can_sign(true)
                .can_encrypt(pgp::composed::EncryptionCaps::None)
                .primary_user_id(cfg.user_id)
                // .subkey(signkey.build().expect("can't build signkey"))
                .build()
                .expect("cannot build prikey params")
                .generate(rand::thread_rng())
                .expect("cannot generate prikey"),
        }
    }

    /// Parse an ASCII-armored secret key.
    ///
    /// # Errors
    /// Returns an error if `armor` isn't a valid armored secret key.
    pub fn from_armor(armor: &str) -> pgp::errors::Result<Self> {
        let r = std::io::BufReader::new(armor.as_bytes());
        Ok(Self { private: pgp::composed::SignedSecretKey::from_armor_single(r)?.0 })
    }

    /// ASCII-armor the secret key.
    ///
    /// # Panics
    /// Panics if the key can't be serialized.
    #[must_use]
    pub fn to_armor(&self) -> String {
        self.private
            .to_armored_string(pgp::composed::ArmorOptions::default())
            .expect("cannot convert to bytes")
    }

    pub fn public(&self) -> pgp::composed::SignedPublicKey {
        self.private.to_public_key()
    }

    /// ASCII-armor the public key.
    ///
    /// # Errors
    /// Returns an error if the public key can't be serialized.
    pub fn public_armor(&self) -> pgp::errors::Result<std::string::String> {
        self.public().to_armored_string(pgp::composed::ArmorOptions::default())
    }

    /// Sign an rpm header. This is equivalent to [`rpm::Package::sign`], except that only the inner
    /// [`rpm::PackageMetadata`] is needed.
    ///
    /// # Errors
    /// Header parsing errors and signing errors are returned.
    pub fn sign_rpm(&self, rpm: &mut rpm::PackageMetadata) -> Result<Vec<u8>, rpm::Error> {
        let signer = rpm::signature::pgp::Signer::new(self.private.primary_key.clone())?;
        let sig = signer.sign(rpm.header_bytes()?.as_slice(), rpm::Timestamp::now())?;
        rpm.signature = rpm::SignatureHeaderBuilder::from_existing(&rpm.signature)?
            .add_openpgp_signature(sig.clone())
            .build()?;
        Ok(sig)
    }

    /// Sign some data.
    ///
    /// # Errors
    /// Propagated from [`pgp::composed::DetachedSignature::sign_text_data`].
    pub fn sign(
        &self,
        data: &[u8],
    ) -> Result<pgp::composed::DetachedSignature, pgp::errors::Error> {
        pgp::composed::DetachedSignature::sign_text_data(
            rand::thread_rng(),
            &self.private.primary_key,
            &pgp::types::Password::empty(),
            pgp::crypto::hash::HashAlgorithm::Sha256,
            data,
        )
    }
}

#[cfg(test)]
mod test {
    #[test]
    fn generate() {
        const USERID: &str = "RPM Fission <nuclearfission-buildsys@example.com>";
        let mgr = super::Mgr::new(String::from(USERID));
        println!("{}", mgr.to_armor());
    }

    #[test]
    fn armor_round_trip() {
        const USERID: &str = "Test <test@example.com>";
        let mgr = super::Mgr::new(String::from(USERID));
        let armor = mgr.to_armor();
        assert!(armor.contains("PGP PRIVATE KEY BLOCK"), "armor missing header");

        let mgr2 = super::Mgr::from_armor(&armor).expect("from_armor should succeed");
        // Public material must be identical after round-trip.
        assert_eq!(
            mgr.public_armor().expect("public_armor"),
            mgr2.public_armor().expect("public_armor")
        );
        // Re-armoring should also be parseable (normalized form may differ slightly,
        // so we compare via second parse rather than string equality).
        let armor2 = mgr2.to_armor();
        let mgr3 = super::Mgr::from_armor(&armor2).expect("second round-trip");
        assert_eq!(mgr.public_armor().unwrap(), mgr3.public_armor().unwrap());
    }

    #[test]
    fn sign_and_verify() {
        const USERID: &str = "Test <test@example.com>";
        let mgr = super::Mgr::new(String::from(USERID));
        let data = b"hello world";

        let sig = mgr.sign(data).expect("sign should succeed");
        // Verifying with the correct data and the public key must succeed.
        sig.verify(&mgr.public(), data).expect("verify should succeed");
    }

    #[test]
    fn verify_fails_on_modified_data() {
        const USERID: &str = "Test <test@example.com>";
        let mgr = super::Mgr::new(String::from(USERID));
        let data = b"hello world";

        let sig = mgr.sign(data).expect("sign should succeed");

        // Modified data must NOT verify.
        let modified = b"hello world!";
        let result = sig.verify(&mgr.public(), modified.as_slice());
        assert!(result.is_err(), "verification of modified data should fail");

        // Also verify that a different key cannot verify.
        let other = super::Mgr::new(String::from("Other <other@example.com>"));
        let result2 = sig.verify(&other.public(), data);
        assert!(result2.is_err(), "verification with wrong key should fail");
    }

    #[test]
    fn debug_redacts_private_key() {
        const USERID: &str = "Test <test@example.com>";
        let mgr = super::Mgr::new(String::from(USERID));
        let debug = format!("{mgr:?}");
        assert!(debug.contains("<private key redacted>"), "Debug must redact, got: {debug}");
        assert!(
            !debug.contains("PGP PRIVATE KEY"),
            "Debug must not leak armored key, got: {debug}"
        );
        // Ensure the actual armor is not accidentally included.
        let armor = mgr.to_armor();
        // The debug string should be short and not contain the bulk of the key.
        assert!(debug.len() < armor.len() / 2, "Debug should be much shorter than armor");
    }
}
