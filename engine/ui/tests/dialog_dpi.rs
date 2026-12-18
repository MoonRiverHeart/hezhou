use hezhou_ui::{thunk, Dialog, Widget};

#[test]
fn dialog_centres_in_physical_framebuffer_at_any_scale() {
    thunk::ui_set_screen_size(1920., 1080.);
    for scale in [1., 1.5, 2.] {
        thunk::ui_set_content_scale(scale);
        let dialog = Dialog::new().with_size(400., 300.);
        let r = dialog.layout();
        assert_eq!((r.x + r.width / 2., r.y + r.height / 2.), (960., 540.));
    }
}
