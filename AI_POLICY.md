# AI Policy

## Communications

Just like all other Fyra Labs projects,
communications using direct LLM output is strictly prohibited.[^1][^2]

## Code

The use of AI for writing code is hereby permitted without the need for explicit notice,
under the following assumptions:

- The user shall be responsible for all issues with the use of AI,
  including and not limited to possible ethical, moral, and environmental issues.
- The user shall try their best to avoid the issues. If you can't, don't use AI.
- Your contributions are always licensed under the license file(s) in the repository.
- It goes without saying AI code subjects to the same requirements as human code.
  Write AI-assisted human-readable code. We do not accept slopped contributions.

### Readability

#### Example: Parameter Restriction by Typing[^3]

```rs
async fn get1(&self, filename: &str) -> Res<Option<String>>;
async fn get2(&self, author: &str)   -> Res<Vec<String>>;
async fn get3(&self, keyword: &str)  -> Res<Vec<String>>;

async fn get_by_filename(&self, filename: Filename<'_>) -> Res<Option<Content>>;
async fn get_by_author(&self, author: Author<'_>)       -> Res<Vec<Content>>;
async fn get_by_keyword(&self, keyword: Keyword<'_>)    -> Res<Vec<Content>>;
```

#### Example: State Machines[^4] 

```rs
pub struct BadMultipartUploadWriter {
  upload: Option<Box<dyn MultipartUpload>>,
  buffer: Vec<u8>,
  ongoing: FuturesUnordered<UploadPart>,
  complete_fut: Option<BoxFuture<'static, Result<(), object_store::Error>>>,
  shutting_down: bool,
}

pub enum GoodMultipartUploadWriter {
  Active {
    upload: Box<dyn MultipartUpload>,
    buffer: Vec<u8>,
    ongoing: FuturesUnordered<UploadPart>,
  },
  Completing {
    fut: std::pin::Pin<Box<dyn Future<Output = object_store::Result<object_store::PutResult>> + Send>>,
  },
  Done,
}
```

#### Example: `itertools`[^5][^6]

The code for `GoodMultipartUploadWriter` looks more sophisticated but its behaviour is well
documented and more predictable.

```rs
impl AsyncWrite for BadMultipartUploadWriter {
  fn poll_write(
      self: Pin<&mut Self>,
      cx: &mut Context<'_>,
      buf: &[u8],
  ) -> Poll<io::Result<usize>> {
    let this = self.as_mut().get_mut();

    // free up some completed futures
    while let Poll::Ready(Some(res)) = this.pending_parts.poll_next_unpin(cx) {
      if let Err(e) = res {
        return Poll::Ready(Err(io::Error::other(e)));
      }
    }

    this.buffer.extend_from_slice(buf);
    while this.buffer.len() >= MIN_PART_SIZE {
      let upload = this
        .upload
        .as_mut()
        .expect("upload already finalized");
      let chunk: Vec<u8> = this.buffer.drain(..MIN_PART_SIZE).collect();
      this.ongoing.push(upload.put_part(PutPayload::from_bytes(chunk.into())));
    }
    Poll::Ready(Ok(buf.len()))
  }
}

impl AsyncWrite for GoodMultipartUploadWriter {
  fn poll_write(
    self: Pin<&mut Self>,
    cx: &mut Context<'_>,
    buf: &[u8],
  ) -> Poll<io::Result<usize>> {
    let Self::Active { upload, buffer, ongoing } = self.get_mut() else {
      tracing::error!("write to inactive MultipartUploadWriter");
      return Poll::Ready(Ok(0));
    };

    // free up some completed futures
    while let Poll::Ready(Some(res)) = ongoing.poll_next_unpin(cx) {
      if let Err(e) = res {
        return Poll::Ready(Err(io::Error::other(e)));
      }
    }

    // buffer: [..len] [len..cap] (before)      [..] (after)
    //                   🭯                         🭯
    //                   │                         │
    // buf:            [..n]     it[0] it[1] .. remainder
    let n = std::cmp::min(buffer.capacity() - buffer.len(), buf.len());
    buffer.extend_from_slice(&buf[..n]);
    if buffer.capacity() != buffer.len() {
      return Poll::Ready(Ok(buf.len()));
    }

    let mut it = buf[n..].chunks_exact(buffer.capacity());
    let mut remainder = Vec::with_capacity(buffer.capacity());
    remainder.extend_from_slice(it.remainder());
    let payload = std::mem::replace(buffer, remainder).into();
    ongoing.push(upload.put_part(PutPayload::from_bytes(payload)));
    for chunk in &mut it {
      ongoing.push(upload.put_part(PutPayload::from_bytes(chunk.to_owned().into())));
    }
    Poll::Ready(Ok(buf.len()))
  }
}
```


[^1]: Blog at https://blog.fyralabs.com/fyra-labs-and-llms/
[^2]: Read the Terra Docs for reference: https://docs.terrapkg.com/contributing/policies/#ai-policy
[^3]: https://github.com/FyraLabs/subatomic/blob/3017bd2b167affc8d9276a5e2f56549cca49282f/crates/kuchiyose/link.rs
[^4]: https://github.com/FyraLabs/subatomic/blob/3017bd2b167affc8d9276a5e2f56549cca49282f/crates/kuchiyose/store.rs#L608-L631
[^5]: https://github.com/FyraLabs/subatomic/pull/161/changes/5127ce7374b108f8a8accb1bad5f4c1356169782#diff-7c415b230422de221bbe22f4674d7689d42ee0fdab81af85e63845729c08ec24L198
[^6]: https://github.com/FyraLabs/subatomic/blob/0a5c6de920b309fbc85c1ac693a406e780f4d702/crates/kuchiyose/store.rs#L69
