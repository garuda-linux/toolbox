//! A look at a part's output for one text, while every event goes on.

use toolbox_plan::protocol::Event;

use super::EventSink;

/// Passes every event on and looks for `marker` in the output.
pub(super) struct Watch<'a> {
    sink: &'a mut dyn EventSink,
    marker: Option<&'static str>,
    seen: bool,
    /// The end of the output so far, since the terminal may cut the
    /// marker across two chunks.
    tail: String,
}

impl<'a> Watch<'a> {
    pub(super) const fn new(sink: &'a mut dyn EventSink, marker: Option<&'static str>) -> Self {
        Self {
            sink,
            marker,
            seen: false,
            tail: String::new(),
        }
    }

    pub(super) const fn seen(&self) -> bool {
        self.seen
    }
}

impl EventSink for Watch<'_> {
    fn send(&mut self, event: Event) {
        if let (Event::Output { step: _, data }, Some(marker)) = (&event, self.marker)
            && !self.seen
        {
            self.tail.push_str(data);
            self.seen = self.tail.contains(marker);

            let keep = self.tail.len().saturating_sub(marker.len());
            let cut = (keep..=self.tail.len())
                .find(|&at| self.tail.is_char_boundary(at))
                .unwrap_or(self.tail.len());

            self.tail.drain(..cut);
        }

        self.sink.send(event);
    }
}
