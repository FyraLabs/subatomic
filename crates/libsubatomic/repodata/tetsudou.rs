use std::sync::LazyLock;

use md5::Digest as _;

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::config::Config::builder()
        .tls_config(
            ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build(),
        )
        .build()
        .new_agent()
});

#[derive(Clone, Debug, serde::Serialize)]
struct TetsudouRepodata {
    timestamp: u64,
    size: u64,
    hashes: Hashes,
}

#[derive(Clone, Debug, serde::Serialize)]
struct Hashes {
    md5: String,
    sha1: String,
    sha256: String,
    sha512: String,
}

#[derive(Debug)]
pub struct TetsudouMetan {
    pub url: std::string::String,
}

#[async_trait::async_trait]
impl super::Metan for TetsudouMetan {
    fn mdtype(&self) -> &'static str {
        "tetsudou"
    }
    fn filename(&self) -> &'static str {
        "tetsudou"
    }
    fn db_count(&self) -> u32 {
        0
    }
    fn db_init(
        &self,
        _env: std::sync::Arc<heed::Env<heed::WithoutTls>>,
        _txn: &mut heed::RwTxn<'_>,
    ) -> heed::Result<()> {
        Ok(())
    }
    fn compute(
        &self,
        _pkg: &crate::pkg::MetanInput,
    ) -> Result<super::MetanComputed, super::MetanError> {
        Ok(super::MetanComputed(Box::new(())))
    }
    fn save(
        &self,
        _txn: &mut heed::RwTxn<'_>,
        _computed: &super::MetanComputed,
    ) -> Result<(), super::MetanError> {
        Ok(())
    }
    fn del(&self, _txn: &mut heed::RwTxn<'_>, _path: &crate::Kiri) -> heed::Result<()> {
        Ok(())
    }
    async fn on_generate<'t, 'db>(
        &self,
        _env: std::sync::Arc<heed::Env<heed::WithoutTls>>,
        _w: std::pin::Pin<Box<dyn tokio::io::AsyncWrite + Send + 't>>,
    ) -> Result<(), super::MetanError> {
        Ok(())
    }
    fn on_ready(&self, _ready: super::MetanReady) -> std::io::Result<Option<super::repomd::Data>> {
        Ok(None)
    }
    fn on_post_repomd(
        &self,
        _env: std::sync::Arc<heed::Env<heed::WithoutTls>>,
        repomd: &super::repomd::repomd,
    ) -> std::io::Result<()> {
        // HACK: assume repomd is serialized as-is
        let mut buf = Vec::new();
        quick_xml::se::to_utf8_io_writer(&mut buf, &repomd).map_err(std::io::Error::other)?;
        let mut md5 = md5::Md5::new();
        let mut sha1 = sha1::Sha1::new();
        let mut sha256 = sha2::Sha256::new();
        let mut sha512 = sha2::Sha512::new();
        md5.update(&buf);
        sha1.update(&buf);
        sha256.update(&buf);
        sha512.update(&buf);
        let hashes = Hashes {
            md5: hex::encode(md5.finalize()),
            sha1: hex::encode(sha1.finalize()),
            sha256: hex::encode(sha256.finalize()),
            sha512: hex::encode(sha512.finalize()),
        };
        let repodata =
            TetsudouRepodata { timestamp: repomd.revision, size: buf.len() as u64, hashes };
        let repodata = serde_json::to_string(&repodata)?;
        let Ok(resp) = (AGENT.post(&self.url).send(&repodata))
            .inspect_err(|err| tracing::error!(?err, url = self.url, "cannot post tetsudou"))
        else {
            return Ok(());
        };
        if !resp.status().is_success() {
            tracing::error!(?resp, "tetsudou received bad status");
        }
        Ok(())
    }
}
