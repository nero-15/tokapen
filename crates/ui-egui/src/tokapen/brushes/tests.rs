use super::*;
use photocraft_color::PixelFormat;
use photocraft_doc::Rect;
use photocraft_paint::{StrokePoint, render_stroke};
use photocraft_raster::Surface;
fn paint(pen: Pen, width: usize, end: f64) -> Surface {
    let mut brush = settings(pen, width);
    brush.color = [0., 0., 0., 1.];
    let mut points = vec![StrokePoint::new(128., 128., 1.)];
    if end > 128. {
        points.push(StrokePoint::new(end, 128., 1.));
    }
    let mut surface = Surface::new(PixelFormat::RGBA32F);
    render_stroke(&mut surface, &brush, &points, None, false, 1.);
    surface
}

#[test]
fn pressure_is_opt_in_and_never_erases_a_light_tap() {
    let mut kit = Kit::default();
    assert!(!kit.adjusted(Pen::Ink).shape_dynamics.enabled);
    kit.pressure = true;
    kit.steady = true;
    for pressure in [0., 0.3, 1.] {
        let mut surface = Surface::new(PixelFormat::RGBA8);
        let mut brush = kit.adjusted(Pen::Ink);
        brush.color = [1.; 4];
        render_stroke(&mut surface, &brush, &[StrokePoint::new(24., 24., pressure)], None, false, 1.);
        assert!(surface.rgba(24, 24)[3] > 0.8);
    }
}
#[test]
fn textures_are_deterministic_and_distinct() {
    let samples = [Pen::Grass, Pen::Fur, Pen::Foam].map(|pen| {
        let read = || paint(pen, 1, 360.).read_region(Rect::new(64, 64, 420, 192));
        let sample = read();
        assert!(sample.iter().any(|v| *v > 0.3));
        assert_eq!(sample, read());
        sample
    });
    assert_ne!(samples[0], samples[1]);
    assert_ne!(samples[1], samples[2]);
}
#[test]
fn magic_tips_leave_distinct_marks_on_white() {
    let neon = paint(Pen::Neon, 1, 128.);
    assert!(neon.rgba(128, 128)[3] > neon.rgba(128, 149)[3]);
    assert!(neon.rgba(128, 149)[3] > 0.);
    let pearls = paint(Pen::Pearl, 1, 128.);
    assert!(pearls.rgba(128, 128)[3] > pearls.rgba(118, 117)[3]);
    let stars = paint(Pen::Stardust, 1, 128.);
    assert!(stars.rgba(128, 128)[3] > 0.);
    assert!((148..180).any(|x| (85..130).any(|y| stars.rgba(x, y)[3] > 0.)));
}

#[test]
fn decorative_strokes_leave_visible_space_between_marks_at_every_width() {
    for pen in [Pen::Dots, Pen::Rainbow, Pen::Star, Pen::Flower, Pen::Heart] {
        for width in 0..3 {
            let surface = paint(pen, width, 1250.);
            // A real gap crosses the entire row of stamps, including the star's points.
            let mut gap = 0;
            let mut separated = 0;
            for x in 128..1250 {
                if (0..256).any(|y| surface.rgba(x, y)[3] > 0.05) {
                    if gap >= 8 {
                        separated += 1;
                    }
                    gap = 0;
                } else {
                    gap += 1;
                }
            }
            assert!(separated >= 3, "{pen:?} at width {width} joined into a stripe");
        }
    }
}

#[test]
fn dots_leave_gaps_and_spray_reaches_outside_the_line() {
    let dots = paint(Pen::Dots, 1, 640.);
    let gaps = (129..620).filter(|&x| dots.rgba(x, 128)[3] == 0.).count();
    assert!((60..400).contains(&gaps));
    let spray = paint(Pen::Spray, 1, 640.);
    let drops = (129..620).filter(|&x| spray.rgba(x, 93)[3] > 0.).count();
    assert!((1..490).contains(&drops));
}

#[test]
fn marker_is_translucent_and_rainbow_varies_even_from_black() {
    let marker = paint(Pen::Marker, 1, 640.);
    let alpha = marker.rgba(300, 128)[3];
    assert!((0.2..0.85).contains(&alpha));
    // Sample a full sheet so the randomized hues cover enough individual stamps.
    let rainbow = paint(Pen::Rainbow, 1, 3400.);
    for channel in 0..3 {
        assert!((130..3400).any(|x| {
            let c = rainbow.rgba(x, 128);
            c[channel] > 0.5 && c[channel] > c[(channel + 1) % 3] + 0.3 && c[channel] > c[(channel + 2) % 3] + 0.3
        }));
    }
}

#[test]
fn star_has_a_solid_center_and_five_separate_points() {
    let star = paint(Pen::Star, 1, 128.);
    assert!(star.rgba(128, 128)[3] > 0.95);
    let radius = settings(Pen::Star, 1).size * 0.32;
    let filled = |i: i32| {
        let (s, c) = (i as f32 * std::f32::consts::TAU / 180.).sin_cos();
        star.rgba((128. + s * radius) as i32, (128. + c * radius) as i32)[3] > 0.5
    };
    assert_eq!((0..180).filter(|&i| filled(i) && !filled(i + 1)).count(), 5);
}

#[test]
fn flower_has_a_hollow_center_and_heart_has_two_lobes() {
    let flower = paint(Pen::Flower, 1, 128.);
    assert!(flower.rgba(128, 128)[3] < 0.05);
    assert!(flower.rgba(128, 90)[3] > 0.95);
    let heart = paint(Pen::Heart, 1, 128.);
    assert!(heart.rgba(128, 84)[3] < 0.05);
    assert!(heart.rgba(98, 84)[3] > 0.95 && heart.rgba(158, 84)[3] > 0.95);
    assert!(heart.rgba(128, 168)[3] > 0.95 && heart.rgba(98, 168)[3] < 0.05);
}

#[test]
fn confetti_tap_has_a_separate_center_piece() {
    let confetti = paint(Pen::Confetti, 1, 128.);
    assert!(confetti.rgba(128, 128)[3] > 0.95);
    for y in 0..256 {
        for x in 0..256 {
            if (16.0..24.0).contains(&(x as f32 - 128.).hypot(y as f32 - 128.)) {
                assert!(confetti.rgba(x, y)[3] < 0.05);
            }
        }
    }
    assert!((0..100).any(|y| (70..186).any(|x| confetti.rgba(x, y)[3] > 0.95)));
}

#[test]
fn every_special_tool_leaves_a_larger_mark_at_each_width() {
    for pen in [Pen::Dots, Pen::Spray, Pen::Marker, Pen::Rainbow, Pen::Star, Pen::Flower, Pen::Heart, Pen::Confetti] {
        let areas = [0, 1, 2].map(|width| {
            let surface = paint(pen, width, 128.);
            (0..256).map(|y| (0..256).filter(|&x| surface.rgba(x, y)[3] > 0.1).count()).sum::<usize>()
        });
        assert!(areas[0] > 0 && areas[0] < areas[1] && areas[1] < areas[2], "{areas:?}");
    }
}
