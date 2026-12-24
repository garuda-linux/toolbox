use core::sync::atomic::Ordering;
use core::time::Duration;
use std::sync::Arc;

use toolbox_state::diagnostics::{Collector, Selection};

use super::super::{DiagnosticsNote, Request};
use super::{Gate, Quick, one, start};
use crate::share::ShareNote;

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_while_an_upload_runs_is_refused() {
    let gate = Arc::new(Gate::default());
    let (handle, mut heard) = start(Quick, Arc::<Gate>::clone(&gate));

    handle.send(Request::Upload("the report shown".to_owned()));
    handle.send(one(Collector::Dmesg));

    assert_eq!(
        heard.recv().await,
        Some(DiagnosticsNote::Upload(ShareNote::Started))
    );

    let early = tokio::time::timeout(Duration::from_millis(200), heard.recv()).await;
    assert!(early.is_err(), "{early:?} came beside the upload");

    gate.open.store(true, Ordering::SeqCst);

    assert!(matches!(
        heard.recv().await,
        Some(DiagnosticsNote::Upload(ShareNote::Uploaded(Ok(_))))
    ));

    handle.send(one(Collector::Dmesg));

    assert_eq!(
        heard.recv().await,
        Some(DiagnosticsNote::Started(Selection::One(Collector::Dmesg)))
    );
}
