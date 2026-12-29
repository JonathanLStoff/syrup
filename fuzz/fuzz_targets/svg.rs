#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_graphics::geometry::Rect;
use syrup_graphics::{Color, SoftwareRenderer, Svg};

fuzz_target!(|data: &[u8]| {
    let Ok(image) = Svg::read(data) else {
        return;
    };
    let _ = image.render(40, 30);
    let mut renderer = SoftwareRenderer::new(40, 30, 1.0, Color::TRANSPARENT);
    renderer.draw(None, |context| {
        image.draw(context, Rect::new(0.0, 0.0, 40.0, 30.0));
    });
});
