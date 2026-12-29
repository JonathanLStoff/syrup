use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use syrup_box2d::*;

const STEP: f32 = 1.0 / 60.0;

fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn world() -> World {
    World::new(at(0.0, -10.0))
}

fn add(world: &mut World, body: BodyDef, shape: Shape, fixture: FixtureDef) -> (BodyId, FixtureId) {
    let body = world.create_body(&body);
    let fixture = world.create_fixture(body, &shape, &fixture).unwrap();
    (body, fixture)
}

fn ball(world: &mut World, x: f32, y: f32) -> (BodyId, FixtureId) {
    add(
        world,
        BodyDef::dynamic(at(x, y)),
        Shape::circle(0.5),
        FixtureDef::default(),
    )
}

fn ground(world: &mut World) -> (BodyId, FixtureId) {
    add(
        world,
        BodyDef::fixed(at(0.0, -0.5)),
        Shape::rectangle(100.0, 1.0),
        FixtureDef::default(),
    )
}

fn run(world: &mut World, seconds: f32) {
    for _ in 0..(seconds / STEP).round() as usize {
        world.step(STEP);
    }
}

fn near(value: f32, wanted: f32, tolerance: f32) {
    assert!(
        (value - wanted).abs() <= tolerance,
        "{value} instead of {wanted}"
    );
}

#[test]
fn falling_and_mass_follow_the_formulas() {
    let mut world = world();
    let (body, _) = ball(&mut world, 0.0, 100.0);
    near(
        world.body(body).unwrap().mass(),
        std::f32::consts::PI * 0.25,
        0.001,
    );
    run(&mut world, 2.0);
    near(world.body(body).unwrap().velocity().y, -20.0, 0.01);
    near(world.body(body).unwrap().position().y, 80.0, 0.2);

    let body = world.create_body(&BodyDef::dynamic(at(50.0, 50.0)));
    world
        .create_fixture(body, &Shape::rectangle(2.0, 3.0), &FixtureDef::default())
        .unwrap();
    near(world.body(body).unwrap().mass(), 6.0, 0.001);
    world.body_mut(body).unwrap().apply_impulse(at(12.0, 0.0));
    near(world.body(body).unwrap().velocity().x, 2.0, 0.001);
    world.body_mut(body).unwrap().apply_force(at(0.0, 60.0));
    world.step(STEP);
    near(world.body(body).unwrap().velocity().y, 0.0, 0.001);
    world.step(STEP);
    near(world.body(body).unwrap().velocity().y, -10.0 * STEP, 0.001);
}

#[test]
fn friction_holds_until_the_slope_is_too_steep() {
    for (friction, slides) in [(0.5_f32, true), (0.7, false)] {
        let mut world = world();
        let grip = FixtureDef {
            friction,
            ..FixtureDef::default()
        };
        let slope = BodyDef {
            angle: 0.6_f32.atan(),
            ..BodyDef::fixed(Vec2::ZERO)
        };
        add(&mut world, slope, Shape::rectangle(100.0, 1.0), grip);
        let up = Vec2::from_angle(slope.angle + FRAC_PI_2);
        let start = BodyDef {
            angle: slope.angle,
            ..BodyDef::dynamic(up * 1.0)
        };
        let (body, _) = add(&mut world, start, Shape::rectangle(1.0, 1.0), grip);
        run(&mut world, 2.0);
        let way = world.body(body).unwrap().position().distance(up);
        let pull = 10.0 * (slope.angle.sin() - friction * slope.angle.cos());
        near(way, if slides { pull * 2.0 } else { 0.0 }, 0.08);
    }
}

#[test]
fn bounces_keep_their_height() {
    let mut world = world();
    ground(&mut world);
    let rubber = FixtureDef {
        restitution: 0.8,
        ..FixtureDef::default()
    };
    let (body, _) = add(
        &mut world,
        BodyDef::dynamic(at(0.0, 5.5)),
        Shape::circle(0.5),
        rubber,
    );
    let mut top = 0.0_f32;
    let mut was_down = false;
    for _ in 0..110 {
        world.step(STEP);
        let body = world.body(body).unwrap();
        was_down |= body.velocity().y > 0.0;
        if was_down {
            top = top.max(body.position().y - 0.5);
        }
    }
    near(top, 5.0 * 0.64, 0.25);
}

#[test]
fn contacts_are_reported() {
    let mut world = world();
    let (_, floor) = ground(&mut world);
    let report = FixtureDef {
        report_force: Some(0.0),
        ..FixtureDef::default()
    };
    let (body, block) = add(
        &mut world,
        BodyDef::dynamic(at(3.0, 0.55)),
        Shape::rectangle(1.0, 1.0),
        report,
    );
    let is_pair = |a, b| (a, b) == (floor, block) || (a, b) == (block, floor);
    let mut began = 0;
    let mut last = None;
    for _ in 0..25 {
        world.step(STEP);
        for event in world.events() {
            match *event {
                ContactEvent::Began { a, b } => began += usize::from(is_pair(a, b)),
                ContactEvent::Hit {
                    force,
                    point,
                    normal,
                    a,
                    b,
                } => {
                    assert!(is_pair(a, b));
                    let up = if a == floor { normal } else { -normal };
                    near(up.y, 1.0, 0.001);
                    near(point.y, 0.0, 0.05);
                    near(point.x, 3.0, 0.55);
                    last = Some(force);
                }
                ContactEvent::Ended { .. } => panic!("it bounced"),
            }
        }
    }
    assert_eq!(began, 1);
    near(last.unwrap(), 10.0, 0.5);
    assert_eq!(world.owner(block), Some(body));
    world.destroy_body(body);
    world.step(STEP);
    assert!(matches!(world.events(), [ContactEvent::Ended { a, b }] if is_pair(*a, *b)));
    assert!(world.body(body).is_none() && world.owner(block).is_none());
}

#[test]
fn sensors_and_filters_decide_what_touches() {
    let falls = |floor: FixtureDef, body: FixtureDef| {
        let mut world = world();
        add(
            &mut world,
            BodyDef::fixed(at(0.0, -0.5)),
            Shape::rectangle(9.0, 1.0),
            floor,
        );
        let (body, _) = add(
            &mut world,
            BodyDef::dynamic(at(0.0, 1.0)),
            Shape::circle(0.5),
            body,
        );
        let mut touched = false;
        for _ in 0..90 {
            world.step(STEP);
            touched |= !world.events().is_empty();
        }
        (world.body(body).unwrap().position().y < -2.0, touched)
    };
    let plain = FixtureDef::default();
    let group = |group| FixtureDef { group, ..plain };
    let kind = |category, mask, group| FixtureDef {
        category,
        mask,
        group,
        ..plain
    };
    assert_eq!(falls(plain, plain), (false, true));
    assert_eq!(
        falls(
            FixtureDef {
                is_sensor: true,
                ..plain
            },
            plain
        ),
        (true, true)
    );
    assert_eq!(falls(group(-3), group(-3)), (true, false));
    assert_eq!(falls(group(-3), group(-4)), (false, true));
    assert_eq!(falls(kind(2, 4, 0), kind(1, 2, 0)), (true, false));
    assert_eq!(falls(kind(2, 1, 0), kind(1, 2, 0)), (false, true));
    assert_eq!(falls(kind(2, 4, 5), kind(1, 2, 5)), (false, true));

    let mut world = world();
    let (_, floor) = ground(&mut world);
    let (ghost, ghost_fixture) = ball(&mut world, 0.0, 1.0);
    let (solid, _) = ball(&mut world, 5.0, 1.0);
    world.set_filter(move |a, b| ![a, b].contains(&ghost_fixture) || ![a, b].contains(&floor));
    run(&mut world, 1.5);
    assert!(world.body(ghost).unwrap().position().y < -2.0);
    near(world.body(solid).unwrap().position().y, 0.5, 0.02);
}

#[test]
fn a_pendulum_swings_in_time() {
    for stiff in [true, false] {
        let mut world = world();
        let hook = world.create_body(&BodyDef::fixed(Vec2::ZERO));
        let place = Vec2::from_angle(-FRAC_PI_2 + 0.1) * 4.0;
        let (body, _) = add(
            &mut world,
            BodyDef::dynamic(place),
            Shape::circle(0.05),
            FixtureDef::default(),
        );
        let joint = if stiff {
            Joint::Distance {
                anchor_a: Vec2::ZERO,
                anchor_b: place,
                spring: None,
            }
        } else {
            Joint::Revolute {
                anchor: Vec2::ZERO,
                limits: None,
                motor: None,
            }
        };
        world.create_joint(hook, body, &joint, false).unwrap();
        let mut crossings = Vec::new();
        let mut before = place.x;
        for step in 0..1200 {
            world.step(STEP);
            let position = world.body(body).unwrap().position();
            near(position.length(), 4.0, 0.02);
            if before > 0.0 && position.x <= 0.0 {
                crossings.push(step as f32 * STEP);
            }
            before = position.x;
        }
        let period = (crossings.last().unwrap() - crossings[0]) / (crossings.len() - 1) as f32;
        near(period, TAU * (4.0_f32 / 10.0).sqrt(), 0.04);
    }
}

#[test]
fn joints_hold() {
    let mut world = World::new(Vec2::ZERO);
    let base = |world: &mut World, x: f32| {
        let turned = BodyDef {
            angle: 0.7,
            ..BodyDef::fixed(at(x, 0.0))
        };
        add(world, turned, Shape::circle(0.2), FixtureDef::default()).0
    };
    let part = |world: &mut World, x: f32, y: f32| {
        let turned = BodyDef {
            angle: -0.4,
            ..BodyDef::dynamic(at(x, y))
        };
        add(
            world,
            turned,
            Shape::rectangle(1.0, 0.5),
            FixtureDef::default(),
        )
        .0
    };

    let (a, wheel) = (base(&mut world, 0.0), part(&mut world, 0.0, 0.0));
    let motor = Some(Motor {
        speed: 3.0,
        strength: 100.0,
    });
    world
        .create_joint(
            a,
            wheel,
            &Joint::Revolute {
                anchor: Vec2::ZERO,
                limits: None,
                motor,
            },
            false,
        )
        .unwrap();

    let (a, stopped) = (base(&mut world, 10.0), part(&mut world, 10.0, 0.0));
    let limits = Some([-0.5, 0.25]);
    world
        .create_joint(
            a,
            stopped,
            &Joint::Revolute {
                anchor: at(10.0, 0.0),
                limits,
                motor,
            },
            false,
        )
        .unwrap();

    let (a, drawer) = (base(&mut world, 20.0), part(&mut world, 21.0, 0.0));
    let axis = Vec2::from_angle(FRAC_PI_4) * 5.0;
    world
        .create_joint(
            a,
            drawer,
            &Joint::Prismatic {
                anchor: at(21.0, 0.0),
                axis,
                limits: Some([0.0, 2.0]),
                motor,
            },
            false,
        )
        .unwrap();

    let (a, tied) = (base(&mut world, 30.0), part(&mut world, 31.0, 0.0));
    world
        .create_joint(
            a,
            tied,
            &Joint::Rope {
                anchor_a: at(30.0, 0.0),
                anchor_b: at(31.0, 0.0),
                length: 3.0,
            },
            false,
        )
        .unwrap();
    world.body_mut(tied).unwrap().set_velocity(at(4.0, 0.0));

    let (a, glued) = (part(&mut world, 40.0, 0.0), part(&mut world, 41.0, 1.0));
    world
        .create_joint(
            a,
            glued,
            &Joint::Weld {
                anchor: at(40.5, 0.5),
            },
            false,
        )
        .unwrap();
    world.body_mut(a).unwrap().set_angular_velocity(2.0);

    let (chassis, tire) = (base(&mut world, 50.0), part(&mut world, 50.0, -1.0));
    let spring = Spring {
        hertz: 2.0,
        damping: 0.7,
    };
    world
        .create_joint(
            chassis,
            tire,
            &Joint::Wheel {
                anchor: at(50.0, -1.0),
                axis: at(0.0, 1.0),
                spring,
                motor,
            },
            false,
        )
        .unwrap();
    world.body_mut(tire).unwrap().set_velocity(at(3.0, 3.0));

    let mut furthest = 0.0_f32;
    for _ in 0..180 {
        world.step(STEP);
        furthest = furthest.max(world.body(tied).unwrap().position().distance(at(30.0, 0.0)));
        near(world.body(tire).unwrap().position().x, 50.0, 0.02);
    }
    let get = |body| world.body(body).unwrap();
    near(get(wheel).angular_velocity(), 3.0, 0.01);
    near(get(wheel).position().length(), 0.0, 0.01);
    near(get(stopped).angle(), -0.4 + 0.25, 0.02);
    let end = at(21.0, 0.0) + Vec2::from_angle(FRAC_PI_4) * 2.0;
    near(get(drawer).position().distance(end), 0.0, 0.03);
    near(get(drawer).angle(), -0.4, 0.01);
    near(furthest, 3.0, 0.05);
    near(
        get(a).position().distance(get(glued).position()),
        2.0_f32.sqrt(),
        0.02,
    );
    near(get(a).angle(), get(glued).angle(), 0.02);
    assert!(get(a).angular_velocity().abs() > 0.1);
    near(get(tire).position().y, -1.0, 0.02);
    near(get(tire).angular_velocity(), 3.0, 0.01);
}

#[test]
fn springs_swing_at_their_rate() {
    let mut world = World::new(Vec2::ZERO);
    let hook = world.create_body(&BodyDef::fixed(Vec2::ZERO));
    let (body, _) = add(
        &mut world,
        BodyDef::dynamic(at(2.0, 0.0)),
        Shape::circle(0.5),
        FixtureDef::default(),
    );
    let spring = Some(Spring {
        hertz: 1.0,
        damping: 0.0,
    });
    let joint = Joint::Distance {
        anchor_a: Vec2::ZERO,
        anchor_b: at(2.0, 0.0),
        spring,
    };
    world.create_joint(hook, body, &joint, false).unwrap();
    world.body_mut(body).unwrap().set_velocity(at(1.0, 0.0));
    let mut turns = Vec::new();
    let mut before = 1.0;
    for step in 0..600 {
        world.step(STEP);
        let speed = world.body(body).unwrap().velocity().x;
        if before > 0.0 && speed <= 0.0 {
            turns.push(step as f32 * STEP);
        }
        before = speed;
    }
    near(
        (turns.last().unwrap() - turns[0]) / (turns.len() - 1) as f32,
        1.0,
        0.03,
    );
}

#[test]
fn the_mouse_drags_and_lets_go() {
    let mut world = world();
    let (floor, _) = ground(&mut world);
    let (body, fixture) = ball(&mut world, 0.0, 0.5);
    run(&mut world, 3.0);
    assert!(!world.body(body).unwrap().is_awake());
    assert_eq!(world.at_point(at(0.2, 0.6)), [fixture]);
    let mouse = world.grab(body, at(0.0, 0.5), 1000.0).unwrap();
    assert_eq!(world.bodies().count(), 2);
    world.drag(mouse, at(4.0, 6.0));
    run(&mut world, 2.0);
    near(
        world.body(body).unwrap().position().distance(at(4.0, 6.0)),
        0.0,
        0.1,
    );
    world.destroy_joint(mouse);
    world.drag(mouse, at(0.0, 0.0));
    run(&mut world, 3.0);
    near(world.body(body).unwrap().position().y, 0.5, 0.02);
    let mouse = world.grab(body, at(4.0, 0.5), 1000.0).unwrap();
    world.destroy_body(body);
    world.drag(mouse, at(1.0, 1.0));
    world.step(STEP);
    assert_eq!(
        world.bodies().map(|(id, _)| id).collect::<Vec<_>>(),
        [floor]
    );
}

#[test]
fn rays_and_areas_find_fixtures() {
    let mut world = world();
    let (_, floor) = ground(&mut world);
    let (_, near_ball) = ball(&mut world, 5.0, 3.0);
    let (_, far_ball) = ball(&mut world, 9.0, 3.0);
    world.step(1e-4);
    let hit = world.cast_ray(at(0.0, 3.0), at(10.0, 3.0)).unwrap();
    assert_eq!(hit.fixture, near_ball);
    near(hit.fraction, 0.45, 0.001);
    near(hit.point.distance(at(4.5, 3.0)), 0.0, 0.001);
    near(hit.normal.distance(at(-1.0, 0.0)), 0.0, 0.001);
    assert!(world.cast_ray(at(0.0, 3.0), at(4.0, 3.0)).is_none());
    assert_eq!(world.in_rectangle(at(6.0, 4.0), at(8.6, 2.0)), [far_ball]);
    let mut all = world.in_rectangle(at(-20.0, -20.0), at(20.0, 20.0));
    all.sort_by_key(|id| {
        [floor, near_ball, far_ball]
            .iter()
            .position(|other| other == id)
    });
    assert_eq!(all, [floor, near_ball, far_ball]);
}

#[test]
fn bullets_do_not_jump_through_walls() {
    for bullet in [true, false] {
        let mut world = World::new(Vec2::ZERO);
        add(
            &mut world,
            BodyDef::fixed(at(5.0, 0.0)),
            Shape::rectangle(0.05, 10.0),
            FixtureDef::default(),
        );
        let fast = BodyDef {
            velocity: at(300.0, 0.0),
            bullet,
            ..BodyDef::dynamic(Vec2::ZERO)
        };
        let (body, _) = add(&mut world, fast, Shape::circle(0.1), FixtureDef::default());
        run(&mut world, 0.5);
        let x = world.body(body).unwrap().position().x;
        println!("bullet {bullet}: {x}");
        assert!(!bullet || x < 5.0, "{x}");
    }
}

#[test]
fn shapes_stand_on_chains() {
    let mut world = world();
    let hills = [at(-10.0, 1.0), at(-5.0, 0.0), at(5.0, 0.0), at(10.0, 1.0)];
    add(
        &mut world,
        BodyDef::fixed(Vec2::ZERO),
        Shape::chain(hills),
        FixtureDef::default(),
    );
    let shapes = [
        Shape::circle(0.5),
        Shape::capsule(at(-0.5, 0.0), at(0.5, 0.0), 0.5),
        Shape::polygon([at(-0.5, -0.5), at(0.5, -0.5), at(0.0, 0.5), at(0.0, 0.0)]),
        Shape::rectangle(1.0, 1.0),
        Shape::rectangle(1.0, 0.5).at(at(0.0, -0.25), 0.0),
    ];
    let bodies: Vec<_> = shapes
        .into_iter()
        .zip([-4.0, -2.0, 0.0, 2.0, 4.0])
        .map(|(shape, x)| {
            add(
                &mut world,
                BodyDef::dynamic(at(x, 1.0)),
                shape,
                FixtureDef::default(),
            )
            .0
        })
        .collect();
    run(&mut world, 3.0);
    for body in bodies {
        near(world.body(body).unwrap().position().y, 0.5, 0.03);
        assert!(!world.body(body).unwrap().is_awake());
    }
}

#[test]
fn wrong_values_are_errors_and_do_not_spread() {
    let mut world = world();
    let body = world.create_body(&BodyDef::dynamic(at(0.0, 5.0)));
    let line = vec![at(0.0, 0.0), at(1.0, 1.0), at(2.0, 2.0)];
    for shape in [
        Shape::circle(0.0),
        Shape::circle(f32::NAN),
        Shape::rectangle(1.0, -1.0),
        Shape::rectangle(f32::INFINITY, 1.0),
        Shape::polygon([]),
        Shape::polygon([at(1.0, 1.0)]),
        Shape::polygon(line),
        Shape::polygon([at(1.0, 1.0); 5]),
        Shape::chain([at(0.0, 0.0)]),
        Shape::closed_chain([at(0.0, 0.0), at(1.0, 0.0)]),
        Shape::circle(1.0).at(at(f32::NAN, 0.0), 0.0),
    ] {
        let result = world.create_fixture(body, &shape, &FixtureDef::default());
        assert_eq!(result, Err(PhysicsError::Shape), "{shape:?}");
    }
    let heavy = FixtureDef {
        density: f32::NAN,
        ..FixtureDef::default()
    };
    assert_eq!(
        world.create_fixture(body, &Shape::circle(1.0), &heavy),
        Err(PhysicsError::Number)
    );
    let weld = Joint::Weld { anchor: Vec2::ZERO };
    assert_eq!(
        world.create_joint(body, body, &weld, false),
        Err(PhysicsError::Body)
    );
    let rope = Joint::Rope {
        anchor_a: Vec2::ZERO,
        anchor_b: Vec2::ZERO,
        length: 0.0,
    };
    let (other, _) = ball(&mut world, 0.0, 20.0);
    assert_eq!(
        world.create_joint(body, other, &rope, false),
        Err(PhysicsError::Number)
    );

    let (broken, _) = ball(&mut world, 10.0, 20.0);
    world
        .body_mut(broken)
        .unwrap()
        .set_velocity(at(f32::NAN, 0.0));
    let jumped = world.create_body(&BodyDef::dynamic(at(f32::INFINITY, 0.0)));
    world
        .create_fixture(jumped, &Shape::circle(1.0), &FixtureDef::default())
        .unwrap();
    run(&mut world, 1.0);
    near(world.body(other).unwrap().velocity().y, -10.0, 0.01);
    assert!(!world.body(broken).unwrap().is_enabled());
    for seconds in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        world.step(seconds);
        world.advance(seconds);
    }
    world.destroy_body(jumped);
    world.destroy_body(jumped);
}

#[test]
fn the_same_world_gives_the_same_result() {
    let result = |chunks: &[f32]| {
        let mut world = world();
        ground(&mut world);
        let bodies: Vec<_> = (0..40)
            .map(|index| ball(&mut world, (index % 7) as f32 * 0.9, 1.0 + index as f32).0)
            .collect();
        for _ in 0..100 {
            chunks.iter().for_each(|seconds| world.advance(*seconds));
        }
        let bits = |body: &BodyId| {
            world
                .body(*body)
                .unwrap()
                .position()
                .to_array()
                .map(f32::to_bits)
        };
        bodies.iter().map(bits).collect::<Vec<_>>()
    };
    let once = result(&[0.0625, 0.0625]);
    assert_eq!(once, result(&[0.0625, 0.0625]));
    assert_eq!(once, result(&[0.03125, 0.09375]));
}

#[test]
fn long_pauses_do_not_run_away() {
    let mut world = world();
    let (body, _) = ball(&mut world, 0.0, 100.0);
    world.advance(3600.0);
    near(
        world.body(body).unwrap().velocity().y,
        -10.0 * 8.0 * STEP,
        0.2,
    );
}
