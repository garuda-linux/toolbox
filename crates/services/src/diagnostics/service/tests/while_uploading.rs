use core::sync::atomic::Ordering;
use core::time::Duration;
use std::sync::Arc;

use toolbox_state::diagnostics::{Collector, Selection};

use super::super::DiagnosticsNote;
use super::{Fake, Quick, one, start, upload};
use crate::share::ShareNote;
use crate::share::tests::Gate;

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_while_an_upload_runs_is_refused() {
    let gate = Arc::new(Gate::default());
    let (handle, mut heard) = start(Quick, Arc::<Gate>::clone(&gate));

    handle.send(upload("the report shown"));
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

#[tokio::test(flavor = "multi_thread")]
async fn a_second_upload_while_one_runs_is_refused() {
    let gate = Arc::new(Gate::default());
    let (handle, mut heard) = start(Fake, Arc::<Gate>::clone(&gate));

    handle.send(upload("first"));
    handle.send(upload("second"));

    assert_eq!(
        heard.recv().await,
        Some(DiagnosticsNote::Upload(ShareNote::Started))
    );

    gate.open.store(true, Ordering::SeqCst);

    assert!(matches!(
        heard.recv().await,
        Some(DiagnosticsNote::Upload(ShareNote::Uploaded(Ok(_))))
    ));
    assert_eq!(gate.posts.load(Ordering::SeqCst), 1);

    handle.send(upload("third"));

    assert_eq!(
        heard.recv().await,
        Some(DiagnosticsNote::Upload(ShareNote::Started))
    );
    assert!(matches!(
        heard.recv().await,
        Some(DiagnosticsNote::Upload(ShareNote::Uploaded(Ok(_))))
    ));
    assert_eq!(gate.posts.load(Ordering::SeqCst), 2);
}
