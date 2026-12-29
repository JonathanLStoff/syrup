use syrup_box2d::*;
use syrup_graphics::geometry::Point;
use syrup_graphics::{Color, SoftwareRenderer};

fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[test]
fn everything_is_drawn_where_it_is() {
    let mut world = World::new(at(0.0, -10.0));
    let plain = FixtureDef::default();
    let ground = world.create_body(&BodyDef::fixed(Vec2::ZERO));
    let hills = [at(-9.0, 2.0), at(-6.0, 0.0), at(6.0, 0.0), at(9.0, 2.0)];
    world
        .create_fixture(ground, &Shape::chain(hills), &plain)
        .unwrap();
    for (x, y, shape) in [
        (-4.0, 0.7, Shape::circle(0.7)),
        (-2.0, 0.5, Shape::capsule(at(-0.5, 0.0), at(0.5, 0.0), 0.5)),
        (0.5, 0.5, Shape::rectangle(1.0, 1.0)),
        (0.7, 1.5, Shape::rectangle(1.0, 1.0)),
        (
            3.0,
            0.5,
            Shape::polygon([at(-0.8, -0.5), at(0.8, -0.5), at(0.0, 0.9)]),
        ),
    ] {
        let body = world.create_body(&BodyDef::dynamic(at(x, y)));
        world.create_fixture(body, &shape, &plain).unwrap();
    }
    let sensor = FixtureDef {
        is_sensor: true,
        ..plain
    };
    world
        .create_fixture(ground, &Shape::circle(1.0).at(at(-6.0, 5.0), 0.0), &sensor)
        .unwrap();
    let weight = world.create_body(&BodyDef::dynamic(at(6.0, 5.0)));
    world
        .create_fixture(weight, &Shape::rectangle(0.8, 0.8), &plain)
        .unwrap();
    let hinge = Joint::Revolute {
        anchor: at(4.0, 7.0),
        limits: None,
        motor: None,
    };
    world.create_joint(ground, weight, &hinge, false).unwrap();
    for _ in 0..10 {
        world.step(1.0 / 60.0);
    }

    let mut picture = SoftwareRenderer::new(800, 400, 1.0, Color::from_rgb8(20, 22, 26));
    let style = DebugDraw::new(Point::new(400.0, 360.0), 40.0);
    picture.draw(None, |canvas| draw(&world, canvas, &style));
    let pixel = |x: f32, y: f32| {
        let (column, row) = ((400.0 + x * 40.0) as usize, (360.0 - y * 40.0) as usize);
        let start = (row * 800 + column) * 4;
        [0, 1, 2].map(|part| picture.pixels()[start + part])
    };
    let empty = [20, 22, 26];
    for (x, y) in [
        (-4.2, 0.9),
        (-2.0, 0.6),
        (0.5, 0.4),
        (0.7, 1.4),
        (3.0, 0.5),
        (-6.0, 5.4),
    ] {
        assert_ne!(pixel(x, y), empty, "{x} {y}");
    }
    for (x, y) in [(-4.0, 2.0), (0.7, 3.0), (3.8, 0.9), (-6.0, 6.2), (0.0, 6.0)] {
        assert_eq!(pixel(x, y), empty, "{x} {y}");
    }
    if let Ok(path) = std::env::var("SYRUP_PICTURE") {
        let image = syrup_graphics::Image::from_rgba(800, 400, picture.pixels().to_vec()).unwrap();
        std::fs::write(
            path,
            image.encode(syrup_graphics::ImageFormat::Png).unwrap(),
        )
        .unwrap();
    }
}
