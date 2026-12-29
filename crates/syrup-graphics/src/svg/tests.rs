use super::Svg;
use crate::geometry::Rect;
use crate::{Color, SoftwareRenderer};

fn svg(content: &str) -> Svg {
    let file = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="80" height="60">{content}</svg>"##
    );
    Svg::read(file.as_bytes()).unwrap()
}

fn drawn(svg: &Svg, scale: f64) -> Vec<u8> {
    let (width, height) = ((80.0 * scale) as u32, (60.0 * scale) as u32);
    let mut renderer = SoftwareRenderer::new(width, height, scale, Color::TRANSPARENT);
    renderer.draw(None, |context| {
        svg.draw(context, Rect::new(0.0, 0.0, 80.0, 60.0))
    });
    renderer.pixels().to_vec()
}

#[cfg(feature = "gpu")]
fn on_card(svg: &Svg, scale: f64) -> Option<Vec<u8>> {
    let gpu = crate::Gpu::shared().ok()?;
    let size = ((80.0 * scale) as u32, (60.0 * scale) as u32);
    let pixels = gpu.draw_pixels(size, scale, Color::TRANSPARENT, |context| {
        svg.draw(context, Rect::new(0.0, 0.0, 80.0, 60.0));
    });
    Some(pixels.unwrap())
}

/// The average difference of a color, and the share of pixels that differ clearly.
fn difference(svg: &Svg, scale: f64, shapes: &[u8]) -> (f64, f64) {
    let image = svg
        .render((80.0 * scale) as u32, (60.0 * scale) as u32)
        .unwrap();
    let pixels = image.pixels.data_as_u8_slice();
    assert_eq!(shapes.len(), pixels.len());
    assert!(pixels.iter().any(|value| *value > 0), "nothing is drawn");
    let differences = shapes.iter().zip(pixels).map(|(a, b)| a.abs_diff(*b));
    let sum: u64 = differences.clone().map(u64::from).sum();
    let clear = differences.filter(|difference| *difference > 24).count();
    let count = pixels.len() as f64;
    (sum as f64 / count, clear as f64 / count)
}

const GRADIENTS: &str = r##"<defs>
<linearGradient id="l" x1="0" y1="0" x2="1" y2="1"><stop stop-color="red"/><stop offset=".6" stop-color="#0f0" stop-opacity=".3"/><stop offset="1" stop-color="blue"/></linearGradient>
<radialGradient id="r" fx=".3" fy=".4"><stop stop-color="#fff"/><stop offset="1" stop-color="#204"/></radialGradient>
<radialGradient id="s" spreadMethod="reflect" gradientUnits="userSpaceOnUse" cx="40" cy="30" r="8" gradientTransform="rotate(20) scale(1.5 .7)"><stop stop-color="#fa0"/><stop offset="1" stop-color="#05f"/></radialGradient>
</defs>"##;

#[test]
fn shapes_look_like_the_reference_renderer() {
    let with_gradients = |content: &str| format!("{GRADIENTS}{content}");
    for (name, content) in [
        ("shapes", r##"<rect x="5" y="5" width="30" height="20" rx="4" fill="#c33"/><circle cx="50" cy="30" r="18" fill="none" stroke="#36c" stroke-width="5" stroke-dasharray="9 4"/>"##.to_owned()),
        ("rules", r##"<path fill-rule="evenodd" d="M10 10H70V50H10ZM20 20H60V40H20Z"/><path fill="#080" d="M30 25q10 -20 20 0t20 10z"/>"##.to_owned()),
        ("groups", r##"<g transform="rotate(15 40 30)" opacity=".5"><rect x="10" y="10" width="40" height="30" fill="red"/><rect x="30" y="20" width="40" height="30" fill="blue"/></g>"##.to_owned()),
        ("blending", r##"<rect width="80" height="60" fill="#fc8"/><circle cx="40" cy="30" r="20" fill="#48c" style="mix-blend-mode:multiply"/>"##.to_owned()),
        ("clips", r##"<clipPath id="c"><circle cx="40" cy="30" r="20"/></clipPath><rect width="80" height="60" fill="#a0f" clip-path="url(#c)"/>"##.to_owned()),
        ("two clips", r##"<clipPath id="c"><circle cx="30" cy="30" r="20"/><rect x="30" y="20" width="40" height="20"/></clipPath><rect width="80" height="60" fill="#a0f" clip-path="url(#c)"/>"##.to_owned()),
        ("linear", with_gradients(r##"<rect x="5" y="15" width="70" height="25" fill="url(#l)"/>"##)),
        ("radial", with_gradients(r##"<rect x="5" y="15" width="70" height="25" fill="url(#r)" fill-opacity=".7"/>"##)),
        ("reflected", with_gradients(r##"<rect width="80" height="60" fill="url(#s)"/>"##)),
        ("gradient line", with_gradients(r##"<path d="M10 40L40 10L70 45" fill="none" stroke-linejoin="round" stroke="url(#r)" stroke-width="9"/>"##)),
        ("filter", r##"<filter id="f"><feGaussianBlur stdDeviation="3"/></filter><g transform="translate(5 3) scale(1.2)"><rect x="20" y="15" width="25" height="20" fill="#093" filter="url(#f)"/></g>"##.to_owned()),
        ("mask", with_gradients(r##"<mask id="m"><rect width="80" height="60" fill="url(#r)"/></mask><g transform="rotate(8)"><rect x="10" y="5" width="60" height="40" mask="url(#m)"/></g>"##)),
        ("pattern", r##"<pattern id="p" width="8" height="8" patternUnits="userSpaceOnUse"><circle cx="4" cy="4" r="3" fill="#e40"/></pattern><g transform="translate(6 4)"><rect width="60" height="48" fill="url(#p)"/></g>"##.to_owned()),
        ("text", r##"<text x="8" y="38" font-family="Nothing" font-size="24" fill="#123">Syrup</text>"##.to_owned()),
    ] {
        let svg = svg(&content);
        for scale in [1.0, 2.5] {
            let mut pictures = vec![("processor", drawn(&svg, scale))];
            #[cfg(feature = "gpu")]
            pictures.extend(on_card(&svg, scale).map(|pixels| ("graphics card", pixels)));
            for (renderer, pixels) in pictures {
            let (average, clear) = difference(&svg, scale, &pixels);
            println!("{name} at {scale} on the {renderer}: {average:.2} {clear:.4}");
            assert!(average < 1.5 && clear < 0.02, "{name} at {scale} on the {renderer}: {average} {clear}");
            }
        }
    }
}

#[test]
fn an_image_keeps_its_proportions() {
    let svg = svg(r##"<rect width="80" height="60"/>"##);
    let image = svg.render(100, 60).unwrap();
    let alpha = |x: usize, y: usize| image.pixels.data_as_u8_slice()[(y * 100 + x) * 4 + 3];
    assert_eq!(
        [alpha(5, 30), alpha(12, 1), alpha(87, 58), alpha(95, 30)],
        [0, 255, 255, 0]
    );
    assert!(svg.render(0, 10).is_err());
    assert!(svg.render(60_000, 60_000).is_err());
}

#[test]
fn links_open_nothing() {
    let path = std::env::temp_dir().join(format!("syrup-svg-{}.svg", std::process::id()));
    let red = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="60"><rect width="80" height="60" fill="red"/></svg>"##;
    std::fs::write(&path, red).unwrap();
    let place = path.display();
    let outside = svg(&format!(
        r##"<image href="{place}" width="80" height="60"/><image href="file://{place}" width="80" height="60"/>"##
    ));
    assert!(drawn(&outside, 1.0).iter().all(|value| *value == 0));
    let inside = red.replace('#', "%23").replace('"', "'");
    let inside = svg(&format!(
        r##"<image href="data:image/svg+xml;utf8,{}" width="80" height="60"/>"##,
        inside.replace('<', "%3C").replace('>', "%3E")
    ));
    assert_eq!(drawn(&inside, 1.0)[..4], [255, 0, 0, 255]);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn hostile_files_are_refused_or_small() {
    for file in [
        "",
        "<svg",
        "<html/>",
        "<svg xmlns='http://www.w3.org/2000/svg' width='0' height='1'/>",
    ] {
        assert!(Svg::read(file.as_bytes()).is_err(), "{file}");
    }
    let deep = format!("{}{}", "<g opacity='.9'>".repeat(5000), "</g>".repeat(5000));
    let file = format!("<svg xmlns='http://www.w3.org/2000/svg'>{deep}</svg>");
    assert!(Svg::read(file.as_bytes()).is_err());
    let count = 100;
    let nested = format!(
        "{}<rect width='80' height='60'/>{}",
        "<g opacity='.99'>".repeat(count),
        "</g>".repeat(count)
    );
    let nested = svg(&nested);
    assert!(drawn(&nested, 1.0)[3] > 0);
    assert!(nested.render(80, 60).is_ok());
}

#[test]
fn text_uses_the_fonts_that_come_along() {
    let file = br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="60"><text y="30">A</text></svg>"##;
    let inter = crate::text::DEFAULT_FONT.to_vec();
    assert!(Svg::read_with_fonts(file, [inter]).is_ok());
    assert!(Svg::read_with_fonts(file, [vec![1, 2, 3]]).is_err());
}
