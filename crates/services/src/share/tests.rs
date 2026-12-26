use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use core::time::Duration;
use std::sync::Arc;
use std::time::Instant;

use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use toolbox_plan::WebUrl;
use toolbox_privatebin::{Paste, RequestError, Transport};
use toolbox_state::diagnostics::{Known, Redacted, redact};

use super::{ShareNote, ShareSink, Sharer, Upload, UploadProblem};

struct Channel(UnboundedSender<ShareNote>);

impl ShareSink for Channel {
    fn note(&self, note: ShareNote) {
        self.0.send(note).ok();
    }
}

/// Holds every upload until `open` is set, like a slow server.
#[derive(Default)]
pub struct Gate {
    pub open: AtomicBool,
    pub posts: AtomicUsize,
}

impl Transport for Gate {
    fn post(&self, _url: &str, _body: &str) -> Result<String, RequestError> {
        self.posts.fetch_add(1, Ordering::SeqCst);

        let deadline = Instant::now() + Duration::from_secs(10);

        while !self.open.load(Ordering::SeqCst) {
            if Instant::now() >= deadline {
                return Err(RequestError::NoAnswer(Arc::new(
                    toolbox_https::ClientError::Io(std::io::Error::other("the gate never opened")),
                )));
            }

            std::thread::sleep(Duration::from_millis(5));
        }

        Ok(r#"{"status":0,"id":"abcdef0123456789","deletetoken":"aa11"}"#.to_owned())
    }
}

fn sharer(transport: Arc<dyn Transport>) -> (Sharer, UnboundedReceiver<ShareNote>) {
    let (notes, heard) = unbounded_channel();
    let sharer = Sharer::new(Handle::current(), transport, Arc::new(Channel(notes)));
    (sharer, heard)
}

fn text(plain: &str) -> Arc<Redacted> {
    Arc::new(redact(plain, &Known::default()))
}

fn paste() -> Paste {
    Paste {
        link: WebUrl::from_static("https://bin.garudalinux.org/?a#key"),
        delete_link: WebUrl::from_static("https://bin.garudalinux.org/?pasteid=a&deletetoken=b"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_starts_once_and_ends_with_a_link() {
    let gate = Arc::new(Gate::default());
    let (sharer, mut heard) = sharer(Arc::<Gate>::clone(&gate));

    assert!(sharer.share(text("the output")));
    assert!(!sharer.share(text("again")));
    assert_eq!(heard.recv().await, Some(ShareNote::Started));

    gate.open.store(true, Ordering::SeqCst);

    let Some(ShareNote::Uploaded(Ok(paste))) = heard.recv().await else {
        panic!("no paste");
    };

    assert!(
        paste
            .link
            .as_str()
            .starts_with("https://bin.garudalinux.org/?abcdef0123456789#")
    );
    assert_eq!(gate.posts.load(Ordering::SeqCst), 1);
    assert!(sharer.share(text("once more")));
}

#[test]
fn an_upload_runs_then_keeps_its_links_or_its_reason() {
    let mut upload = Upload::default();

    assert_eq!(upload, Upload::Idle);
    assert!(!upload.apply(ShareNote::Started));
    assert_eq!(upload, Upload::Running);
    assert!(upload.running());
    assert!(upload.apply(ShareNote::Uploaded(Ok(paste()))));
    assert_eq!(upload, Upload::Done(paste()));
    assert_eq!(upload.paste(), Some(&paste()));

    let problem = UploadProblem::Network("no route to host".to_owned());

    upload.start();
    assert_eq!(upload.paste(), None);
    assert!(!upload.apply(ShareNote::Uploaded(Err(problem.clone()))));
    assert_eq!(upload, Upload::Failed(problem));

    upload.clear();
    assert_eq!(upload, Upload::Idle);
}

#[test]
fn only_a_done_upload_has_links() {
    for upload in [
        Upload::Idle,
        Upload::Running,
        Upload::Failed(UploadProblem::Stopped),
    ] {
        assert_eq!(upload.paste(), None);
    }
}

#[test]
fn an_upload_never_prints_its_links() {
    let upload = Upload::Done(Paste {
        link: WebUrl::from_static("https://bin.example/?abc#secretkey"),
        delete_link: WebUrl::from_static(
            "https://bin.example/?pasteid=abc&deletetoken=secrettoken",
        ),
    });

    let printed = format!("{upload:?}");

    assert!(!printed.contains("secretkey"), "{printed}");
    assert!(!printed.contains("secrettoken"), "{printed}");
    assert!(printed.contains("Done"), "{printed}");
}
