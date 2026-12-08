use std::os::unix::ffi::OsStrExt;

#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("bad filename: `Path::file_name` returned `None`")]
    BadFileName,
    #[error("not utf-8: {0}")]
    NotUtf8(#[from] std::str::Utf8Error),
}

/// Bytestr guaranteed to be a valid utf-8 filename.
///
/// This is equivalent to in Nim:
/// ```nim
/// type Kiri = distinct string
/// ```
/// but with the guarantees that the inner `str` must be a valid filename.
#[repr(transparent)]
#[derive(Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Kiri(str);

impl Kiri {
    /// Treat `bytes` as a valid filename and cast directly.
    ///
    /// # Safety
    /// `bytes` must be valid utf-8 and a valid filename (non-empty, not `.` or `..`, no `/`).
    #[inline]
    #[must_use]
    pub const unsafe fn from_bytes_unchecked(bytes: &[u8]) -> &Self {
        // SAFETY: `Kiri` is `#[repr(transparent)]` over `str` and `[u8]`.
        unsafe { &*(std::ptr::from_ref(bytes) as *const Self) }
    }

    /// Treat `s` as a valid filename and cast directly.
    ///
    /// # Safety
    /// `s` must be a valid filename (non-empty, not `.` or `..`, no `/`).
    #[inline]
    #[must_use]
    pub const unsafe fn from_str_unchecked(s: &str) -> &Self {
        // SAFETY: `Kiri` is `#[repr(transparent)]` over `str` and `[u8]`.
        unsafe { &*(std::ptr::from_ref(s) as *const Self) }
    }

    /// Check that the given string is a valid utf-8 filename and cast.
    ///
    /// # Errors
    /// Returns [`Error::NotUtf8`] or [`Error::BadFileName`] if `bytes` isn't a valid filename.
    #[inline]
    pub fn from_bytes(bytes: &[u8]) -> Result<&Self, Error> {
        Self::from_str(core::str::from_utf8(bytes)?)
    }

    /// Check that the given string is a valid filename and cast.
    ///
    /// # Errors
    /// Returns [`Error::BadFileName`] if `s` isn't a valid filename.
    #[inline]
    #[expect(clippy::should_implement_trait, reason = "`FromStr` can't return a borrowed `&Self`")]
    pub fn from_str(s: &str) -> Result<&Self, Error> {
        if s == "." || s == ".." || s.contains('/') || s.is_empty() {
            return Err(Error::BadFileName);
        }
        // SAFETY: confirmed by above that s is a valid filename
        Ok(unsafe { Self::from_str_unchecked(s) })
    }

    /// Take the last component of `l` as a filename.
    ///
    /// # Errors
    /// Returns [`Error::BadFileName`] if `l` has no filename.
    #[inline]
    pub fn from_link(l: &crate::Link) -> Result<&Self, Error> {
        let bytes = l.as_path().file_name().ok_or(Error::BadFileName)?.as_bytes();
        // SAFETY: `l` is valid utf-8
        Ok(unsafe { Self::from_str_unchecked(str::from_utf8_unchecked(bytes)) })
    }

    /// Obtain from a path.
    ///
    /// # Errors
    /// Returns [`Error::BadFileName`] if `p` has no filename, or [`Error::NotUtf8`] if it isn't
    /// valid utf-8.
    #[inline]
    pub fn new(p: &std::path::Path) -> Result<&Self, Error> {
        // bytes must be valid filename
        let bytes = p.file_name().ok_or(Error::BadFileName)?.as_bytes();
        // SAFETY: str::from_utf8(bytes) must be valid utf-8 filename
        Ok(unsafe { Self::from_str_unchecked(str::from_utf8(bytes)?) })
    }

    #[inline]
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Kiri {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)?;
        Ok(())
    }
}

impl PartialEq<str> for Kiri {
    fn eq(&self, other: &str) -> bool {
        &self.0 == other
    }
}

impl PartialEq<Kirifuda> for Kiri {
    fn eq(&self, other: &Kirifuda) -> bool {
        **other == self.0
    }
}
impl PartialEq<&Kirifuda> for Kiri {
    fn eq(&self, other: &&Kirifuda) -> bool {
        ***other == self.0
    }
}

/// Owned [`Kiri`].
#[derive(
    Clone,
    Debug,
    Default,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Deserialize,
    serde::Serialize,
)]
#[serde(try_from = "String", into = "String")]
#[expect(clippy::unsafe_derive_deserialize, reason = "deserializing goes through `from_string`")]
pub struct Kirifuda(String);

impl From<Kirifuda> for String {
    fn from(k: Kirifuda) -> Self {
        k.0
    }
}

impl TryFrom<String> for Kirifuda {
    type Error = Error;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::from_string(s)
    }
}

impl Kirifuda {
    #[inline]
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }

    /// Check that `s` is a valid filename and wrap it.
    ///
    /// # Errors
    /// Returns [`Error::BadFileName`] if `s` isn't a valid filename.
    #[inline]
    pub fn from_string(s: String) -> Result<Self, Error> {
        if s == "." || s == ".." || s.contains('/') || s.is_empty() {
            return Err(Error::BadFileName);
        }
        // SAFETY: confirmed by above that s is a valid filename
        Ok(unsafe { Self::from_string_unchecked(s) })
    }

    /// Wrap `s` without checking it.
    ///
    /// # Safety
    /// `s` must be a valid filename (non-empty, not `.` or `..`, no `/`).
    #[inline]
    #[must_use]
    pub const unsafe fn from_string_unchecked(s: String) -> Self {
        Self(s)
    }
}

impl std::fmt::Display for Kirifuda {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::ops::Deref for Kirifuda {
    type Target = Kiri;

    fn deref(&self) -> &Self::Target {
        // SAFETY: Kirifuda guarantees it is also a valid Kiri
        unsafe { Kiri::from_str_unchecked(&self.0) }
    }
}

impl std::borrow::Borrow<Kiri> for Kirifuda {
    fn borrow(&self) -> &Kiri {
        // SAFETY: Kirifuda guarantees it is also a valid Kiri
        unsafe { Kiri::from_str_unchecked(&self.0) }
    }
}

impl ToOwned for Kiri {
    type Owned = Kirifuda;

    fn to_owned(&self) -> Self::Owned {
        Kirifuda(self.0.to_owned())
    }
}

impl AsRef<Self> for Kiri {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl AsRef<Kiri> for Kirifuda {
    fn as_ref(&self) -> &Kiri {
        self
    }
}

impl AsRef<std::path::Path> for Kiri {
    fn as_ref(&self) -> &std::path::Path {
        std::path::Path::new(self.as_str())
    }
}
