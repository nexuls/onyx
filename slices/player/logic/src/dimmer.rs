//! [`Dimmer`]: shows HDR films on ordinary screens (PLY-09).
//!
//! Such films say how bright each point is, up to thousands of candela, and shown as they
//! are they look grey and flat. `ffmpeg` could convert them, but only with a filter that many
//! builds lack, and that is too slow for 4K. So it hands over pictures with ten bits for each
//! colour, and the light is brought into the range of the screen here.
//!
//! White paper in a film is as bright as white in ordinary films (203 candela, as ITU-R
//! BT.2408 wants it). What is less bright than most of that stays exactly as it is, and
//! everything brighter is pressed into what is left.

use std::sync::LazyLock;
use std::thread;

use crate::film::Colours;

/// The brightness of white paper, in candela.
const PAPER: f32 = 203.0;
/// The brightest point of most films, and that of the screens which HLG is meant for.
const BRIGHTEST: f32 = 1000.0;
/// Up to this part of [`PAPER`] nothing changes.
const KNEE: f32 = 0.7;

/// Ordinary films are made for screens with this curve.
const GAMMA: f32 = 2.4;

/// Steps of a colour with ten bits.
const STEPS: u16 = 1024;

/// The least light that the tables tell from none, 20 halvings below 1, and how many places
/// they have for each halving. Dark light needs finer steps than bright light, as the eye
/// sees proportions.
const LEAST: f32 = 1.0 / 1_048_576.0;
const HALVINGS: u32 = 20;
const FINE: u32 = 256;

/// From the wide colours of these films (BT.2020) to those of ordinary screens: what each of
/// red, green and blue gives to the three, and at the end to the brightness of the whole.
const RED: [f32; 4] = [1.6605, -0.1246, -0.0182, 0.2627];
const GREEN: [f32; 4] = [-0.5876, 1.1329, -0.1006, 0.678];
const BLUE: [f32; 4] = [-0.0728, -0.0083, 1.1187, 0.0593];

/// More threads would take the processor from the decoder.
const MOST_THREADS: usize = 4;

/// Tables, since a film in 4K leaves only a few billionths of a second for each point.
pub(crate) struct Dimmer {
    /// What each step of red, green and blue gives. 1 is the light of [`PAPER`] with PQ, and
    /// the brightest of the scene in HLG.
    red: Vec<[f32; 4]>,
    green: Vec<[f32; 4]>,
    blue: Vec<[f32; 4]>,
    /// HLG tells the light of the scene. By this the screen makes it brighter.
    screen: Option<Vec<f32>>,
    /// What the screen gets for light from 0 to 1.
    shown: Vec<u8>,
}

static PQ: LazyLock<Dimmer> = LazyLock::new(|| Dimmer::new(pq, None));
static HLG: LazyLock<Dimmer> = LazyLock::new(|| {
    let screen = |light: f32| light.powf(0.2) * BRIGHTEST / PAPER;
    Dimmer::new(hlg, Some(screen))
});

impl Dimmer {
    /// `None` for ordinary films.
    pub(crate) fn of(colours: Colours) -> Option<&'static Self> {
        match colours {
            Colours::AsTold | Colours::High => None,
            Colours::Pq => Some(&PQ),
            Colours::Hlg => Some(&HLG),
        }
    }

    fn new(light: fn(f32) -> f32, screen: Option<fn(f32) -> f32>) -> Self {
        let gives = |share: [f32; 4]| {
            let steps = 0..STEPS;
            steps
                .map(|step| {
                    let light = light(f32::from(step) / f32::from(STEPS - 1));
                    share.map(|share| share * light)
                })
                .collect()
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it lies between 0 and 255"
        )]
        let shown = |light: f32| (light.powf(1.0 / GAMMA) * 255.0).round() as u8;
        let mut shown: Vec<_> = fine().map(shown).collect();
        // The first place also stands for no light at all.
        shown[0] = 0;
        Self {
            red: gives(RED),
            green: gives(GREEN),
            blue: gives(BLUE),
            screen: screen.map(|screen| fine().map(screen).collect()),
            shown,
        }
    }

    /// Turns a picture with ten bits for each colour into the usual form, in its place.
    pub(crate) fn dim(&self, picture: &mut [u8]) {
        let threads = thread::available_parallelism().map_or(1, |all| all.get() / 2);
        let points = picture.as_chunks_mut::<4>().0;
        let part = points.len().div_ceil(threads.clamp(1, MOST_THREADS)).max(1);
        thread::scope(|scope| {
            for points in points.chunks_mut(part) {
                scope.spawn(|| points.iter_mut().for_each(|point| self.dim_point(point)));
            }
        });
    }

    fn dim_point(&self, point: &mut [u8; 4]) {
        let bits = u32::from_le_bytes(*point);
        // Two bits are empty, and then come red, green and blue.
        let step = |shift: u32| (bits >> shift & 0x3ff) as usize;
        let (red, green, blue) = (self.red[step(20)], self.green[step(10)], self.blue[step(0)]);
        let light = |at: usize| red[at] + green[at] + blue[at];
        let light = [light(0), light(1), light(2), light(3)];
        let gain = match &self.screen {
            Some(screen) => screen[place(light[3])],
            None => 1.0,
        };
        // All three by the same factor, or the colour would change.
        let most = larger(larger(light[0], light[1]), light[2]) * gain;
        let factor = gain * press(most);
        let shown = |light: f32| self.shown[place(light * factor)];
        *point = [shown(light[2]), shown(light[1]), shown(light[0]), 0xff];
    }
}

/// Where a light from 0 to 1 is in a table. The first bits of a number are its halvings and
/// then its finer steps, which is just how the tables are laid out.
fn place(light: f32) -> usize {
    let light = light.clamp(LEAST, 1.0);
    ((light.to_bits() - LEAST.to_bits()) >> (f32::MANTISSA_DIGITS - 1 - FINE.ilog2())) as usize
}

/// The light of each place.
fn fine() -> impl Iterator<Item = f32> {
    (0..=HALVINGS * FINE).map(|place| {
        f32::from_bits(LEAST.to_bits() + (place << (f32::MANTISSA_DIGITS - 1 - FINE.ilog2())))
    })
}

/// Light above the knee is pressed together, so that the brightest becomes 1. This is what it
/// is multiplied with. It begins as steep as the light below the knee ends, so that no edge
/// can be seen.
const fn press(light: f32) -> f32 {
    const MOST: f32 = BRIGHTEST / PAPER - KNEE;
    /// So that [`MOST`] above the knee is exactly what is left above it.
    const BEND: f32 = 1.0 / (1.0 - KNEE) - 1.0 / MOST;
    if light <= KNEE {
        return 1.0;
    }
    let above = if light < KNEE + MOST {
        light - KNEE
    } else {
        MOST
    };
    let below = 1.0 + BEND * above;
    // The same as `(KNEE + above / below) / light`, but divides only once.
    (KNEE * below + above) / (below * light)
}

/// Without the care of `f32::max` for what is no number, which none of these is.
const fn larger(one: f32, other: f32) -> f32 {
    if one > other { one } else { other }
}

/// The light of a step, as SMPTE ST 2084 has it.
fn pq(step: f32) -> f32 {
    let root = step.powf(32.0 / 2523.0);
    let part = (root - 0.835_937_5).max(0.0) / (18.851_563 - 18.6875 * root);
    part.powf(8192.0 / 1305.0) * 10_000.0 / PAPER
}

/// The light of a step, as ARIB STD-B67 has it.
fn hlg(step: f32) -> f32 {
    if step <= 0.5 {
        step * step / 3.0
    } else {
        (((step - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92) / 12.0
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use onyx_core::AbsPath;

    use super::*;
    use crate::decoder::Decoder as _;
    use crate::still::still_at;

    /// A grey point, as a part of the ten bits.
    fn grey(dimmer: &Dimmer, step: u32) -> u8 {
        let mut point = (step << 20 | step << 10 | step).to_le_bytes();
        dimmer.dim(&mut point);
        let [blue, green, red, over] = point;
        assert!(blue.abs_diff(green) <= 1 && red.abs_diff(green) <= 1 && over == 0xff);
        green
    }

    #[test]
    fn light_lands_where_the_standards_say() {
        // 100, 203 and 1000 candela, in steps of ten bits.
        for (step, light) in [(520_u16, 100.0), (594, 203.0), (769, 1000.0)] {
            let found = pq(f32::from(step) / 1023.0) * PAPER;
            assert!((found / light - 1.0).abs() < 0.02, "{step}: {found}");
        }
        assert!((hlg(1.0) - 1.0).abs() < 1e-3 && hlg(0.0) < 1e-6);
    }

    /// Skin with 60 % of the light of paper, calculated the way from the screen to the file.
    #[test]
    fn colours_are_those_of_the_ordinary_film() {
        for (dimmer, [red, green, blue]) in [(&*PQ, [518, 476, 437]), (&*HLG, [652, 558, 461])] {
            let mut point = u32::to_le_bytes(red << 20 | green << 10 | blue);
            dimmer.dim(&mut point);
            let near = point.iter().zip([130_u8, 154, 206, 255]);
            assert!(
                near.clone().all(|(is, wanted)| is.abs_diff(wanted) <= 1),
                "{point:?}"
            );
        }
    }

    #[test]
    fn white_stays_bright_and_nothing_is_lost_above_it() {
        for (dimmer, white) in [(&*PQ, 594), (&*HLG, 767)] {
            let all: Vec<_> = (0..1024).map(|step| grey(dimmer, step)).collect();
            assert!(all.is_sorted(), "a brighter point is darker");
            assert_eq!(all[0], 0);
            let paper = all[white];
            assert!((230..245).contains(&paper), "white is {paper}");
            // Clouds and lamps can still be told from paper.
            assert_eq!(all[1023], 255);
            assert!(all[white + 80] > paper + 5);
        }
    }

    /// With the real `ffmpeg`, where that is installed: white paper in both ways.
    #[test]
    fn the_light_of_a_file_arrives() {
        let Some(ffmpeg) = onyx_platform::ffmpeg::Ffmpeg::installed() else {
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        for (name, step) in [("smpte2084", 573), ("arib-std-b67", 721)] {
            let path = folder.path().join(format!("{name}.mkv"));
            let paper = format!(
                "color=gray:s=64x64:d=1,format=yuv420p10le,lutyuv=y={step}:u=512:v=512,\
                 setparams=color_trc={name}:colorspace=bt2020nc:color_primaries=bt2020:range=tv"
            );
            let made = std::process::Command::new("ffmpeg")
                .args(["-v", "quiet", "-f", "lavfi", "-i", &paper, "-c:v", "ffv1"])
                .arg(&path)
                .status();
            assert!(made.unwrap().success());
            let path = AbsPath::parse(path).unwrap();
            let film = ffmpeg.film(&path).unwrap();
            assert!(film.vision.as_ref().unwrap().is_bright());
            let still = still_at(&ffmpeg, (&path, &film), Duration::ZERO, (32.0, 32.0)).unwrap();
            let point = still.pixels[..4].to_vec();
            let is_paper = point[..3].iter().all(|it| (228..245).contains(it));
            assert!(is_paper && point[3] == 0xff, "{name}: {point:?}");
        }
    }

    #[test]
    #[ignore = "measures"]
    fn how_long_a_large_picture_takes() {
        let mut picture = vec![0x55; 2560 * 1440 * 4];
        PQ.dim(&mut picture);
        let start = std::time::Instant::now();
        for _ in 0..50 {
            PQ.dim(&mut picture);
        }
        println!("{:?} for each", start.elapsed() / 50);
    }
}
