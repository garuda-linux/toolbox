use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::focused;

use super::{news, page, post};
use crate::testing::PageFixture;

#[test]
fn tab_takes_the_links_to_the_news_sites_from_left_to_right() {
    let mut harness = page(PageFixture {
        news: Some(news(vec![post("A post", None)])),
        ..PageFixture::default()
    });

    harness.get_by_label("Garuda forum").focus();
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();

    assert_eq!(focused(&harness).as_deref(), Some("Arch news"));
}
