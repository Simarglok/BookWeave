//! Reading what is sent to the server.
//!
//! An answer before the end of the body can reach a browser as a broken
//! connection. So also a body that is of no use is read, and thrown away.

use super::problem::Problem;
use crate::sites::ao3::download;
use axum::body::{Body, Bytes, HttpBody};
use axum::http::StatusCode;
use std::pin::Pin;

/// The next part, or None at the end.
async fn next(body: &mut Body) -> Result<Option<Bytes>, Problem> {
    loop {
        let frame = std::future::poll_fn(|cx| Pin::new(&mut *body).poll_frame(cx)).await;
        let Some(frame) = frame else {
            return Ok(None);
        };
        let broken = |_| {
            Problem::new(
                StatusCode::BAD_REQUEST,
                "bad_request",
                "Файл передан не до конца.",
                "The file did not arrive as a whole.",
            )
        };
        if let Ok(part) = frame.map_err(broken)?.into_data() {
            return Ok(Some(part));
        }
    }
}

/// A body that is not larger than `limit`.
pub async fn whole(mut body: Body, limit: usize) -> Result<Vec<u8>, Problem> {
    let mut data = vec![];
    while let Some(part) = next(&mut body).await? {
        if data.len() + part.len() > limit {
            drop(data);
            while next(&mut body).await?.is_some() {}
            return Err(download::Error::TooLarge.into());
        }
        data.extend_from_slice(&part);
    }
    Ok(data)
}

/// The body of a refused request. Who may not call cannot send for ever.
pub async fn discard(mut body: Body) {
    let mut left = download::SIZE_LIMIT;
    while let Ok(Some(part)) = next(&mut body).await {
        if part.len() > left {
            return;
        }
        left -= part.len();
    }
}
