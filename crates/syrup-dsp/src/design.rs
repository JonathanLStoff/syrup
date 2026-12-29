//! Classic steep filters, designed as second-order sections that run one after another.

use std::f64::consts::{FRAC_PI_2, PI};

use realfft::num_complex::Complex;
use syrup_audio_basics::Sample;

use crate::{Biquad, BiquadCoefficients, DspError, ProcessContext, ProcessSpec, Processor};

type Root = Complex<f64>;

const MOST_ORDER: usize = 20;

/// The shape of a filter. Ripple and attenuation are in decibels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Family {
    /// No ripple. The edge frequency is 3 dB down.
    Butterworth,
    /// Ripple in the pass band. The edge is where the response leaves the ripple.
    Chebyshev1 { ripple: f64 },
    /// Ripple in the stop band. The edge is where the attenuation is reached.
    Chebyshev2 { attenuation: f64 },
    /// Ripple in both and the steepest slope. The edge is where the response leaves the ripple.
    Elliptic { ripple: f64, attenuation: f64 },
}

/// What a filter lets through, with edge frequencies in hertz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Response {
    LowPass(f64),
    HighPass(f64),
    BandPass(f64, f64),
    BandStop(f64, f64),
}

struct Roots {
    zeros: Vec<Root>,
    poles: Vec<Root>,
    gain: f64,
}

fn product(roots: &[Root], offset: f64) -> Root {
    roots.iter().map(|root| offset - root).product()
}

fn both(root: Root) -> [Root; 2] {
    [root, root.conj()]
}

fn agm(mut a: f64, mut b: f64) -> f64 {
    while (a - b).abs() > a * 1.0e-15 {
        (a, b) = ((a + b) / 2.0, (a * b).sqrt());
    }
    a
}

/// The elliptic modulus whose degree equation holds for this order and selectivity.
fn modulus(order: usize, selectivity: f64) -> f64 {
    let complement = ((1.0 - selectivity) * (1.0 + selectivity)).sqrt();
    let nome = (-PI * agm(1.0, complement) / agm(1.0, selectivity) / order as f64).exp();
    let top: f64 = (1..12).map(|m| nome.powi(m * (m + 1))).sum();
    let bottom: f64 = (1..12).map(|m| nome.powi(m * m)).sum();
    4.0 * nome.sqrt() * ((1.0 + top) / (1.0 + 2.0 * bottom)).powi(2)
}

fn landen(mut modulus: f64) -> Vec<f64> {
    let mut steps = Vec::new();
    while modulus > 1.0e-16 && steps.len() < 16 {
        let complement = ((1.0 - modulus) * (1.0 + modulus)).sqrt();
        modulus = (modulus / (1.0 + complement)).powi(2);
        steps.push(modulus);
    }
    steps
}

fn ascend(steps: &[f64], start: Root) -> Root {
    steps.iter().rev().fold(start, |value, step| {
        value * (1.0 + step) / (1.0 + value * value * *step)
    })
}

fn inverse_sn(steps: &[f64], modulus: f64, value: Root) -> Root {
    let mut value = value;
    let mut previous = modulus;
    for step in steps {
        let root = (1.0 - value * value * previous * previous).sqrt();
        value = value / (1.0 + root) * (2.0 / (1.0 + step));
        previous = *step;
    }
    value.asin() / FRAC_PI_2
}

/// A low-pass with its edge at 1 radian per second.
fn prototype(family: Family, order: usize) -> Roots {
    let n = order as f64;
    let angles = || (0..order).map(move |index| PI * (2 * index + 1) as f64 / (2.0 * n));
    let from_db = |db: f64| (10.0f64.powf(db / 10.0) - 1.0).sqrt();
    let is_even = order % 2 == 0;
    match family {
        Family::Butterworth => Roots {
            zeros: Vec::new(),
            poles: angles()
                .map(|angle| Root::new(-angle.sin(), angle.cos()))
                .collect(),
            gain: 1.0,
        },
        Family::Chebyshev1 { ripple } => {
            let epsilon = from_db(ripple);
            let spread = (1.0 / epsilon).asinh() / n;
            let poles: Vec<Root> = angles()
                .map(|angle| Root::new(-spread.sinh() * angle.sin(), spread.cosh() * angle.cos()))
                .collect();
            let gain = product(&poles, 0.0).re;
            Roots {
                zeros: Vec::new(),
                poles,
                gain: if is_even {
                    gain / epsilon.hypot(1.0)
                } else {
                    gain
                },
            }
        }
        Family::Chebyshev2 { attenuation } => {
            let spread = from_db(attenuation).asinh() / n;
            let poles: Vec<Root> = angles()
                .map(|angle| {
                    Root::new(-spread.sinh() * angle.sin(), spread.cosh() * angle.cos()).inv()
                })
                .collect();
            let zeros: Vec<Root> = angles()
                .enumerate()
                .filter(|(index, _)| 2 * index + 1 != order)
                .map(|(_, angle)| Root::new(0.0, 1.0 / angle.cos()))
                .collect();
            let gain = (product(&poles, 0.0) / product(&zeros, 0.0)).re;
            Roots { zeros, poles, gain }
        }
        Family::Elliptic {
            ripple,
            attenuation,
        } => {
            let epsilon = from_db(ripple);
            let selectivity = epsilon / from_db(attenuation);
            let modulus = modulus(order, selectivity);
            let steps = landen(modulus);
            let shift =
                -Root::i() * inverse_sn(&landen(selectivity), selectivity, Root::i() / epsilon) / n;
            let cd = |u: Root| ascend(&steps, (u * FRAC_PI_2).cos());
            let mut zeros = Vec::new();
            let mut poles = Vec::new();
            for index in 0..order / 2 {
                let place = Root::from((2 * index + 1) as f64 / n);
                zeros.extend(both(Root::i() / (cd(place) * modulus)));
                poles.extend(both(Root::i() * cd(place - Root::i() * shift)));
            }
            if !is_even {
                let sn = ascend(&steps, (Root::i() * shift * FRAC_PI_2).sin());
                poles.push(Root::from((Root::i() * sn).re));
            }
            let gain = (product(&poles, 0.0) / product(&zeros, 0.0)).re;
            Roots {
                zeros,
                poles,
                gain: if is_even {
                    gain / epsilon.hypot(1.0)
                } else {
                    gain
                },
            }
        }
    }
}

impl Roots {
    fn missing_zeros(&self) -> usize {
        self.poles.len() - self.zeros.len()
    }

    fn each(&mut self, change: impl Fn(Root) -> Root) {
        for root in self.zeros.iter_mut().chain(&mut self.poles) {
            *root = change(*root);
        }
    }

    fn invert(&mut self, edge: f64) {
        let missing = self.missing_zeros();
        self.gain *= (product(&self.zeros, 0.0) / product(&self.poles, 0.0)).re;
        self.each(|root| edge / root);
        self.zeros.extend(vec![Root::ZERO; missing]);
    }

    /// Turns every root into the two that a band around `centre` needs.
    fn split(&mut self, centre: f64) {
        for roots in [&mut self.zeros, &mut self.poles] {
            *roots = roots
                .iter()
                .flat_map(|root| {
                    let offset = (root * root - centre * centre).sqrt();
                    [root + offset, root - offset]
                })
                .collect();
        }
    }

    fn shape(&mut self, response: Response, sample_rate: f64) {
        let warp = |frequency: f64| (PI * frequency / sample_rate).tan();
        let missing = self.missing_zeros();
        match response {
            Response::LowPass(edge) => {
                let edge = warp(edge);
                self.each(|root| root * edge);
                self.gain *= edge.powi(missing as i32);
            }
            Response::HighPass(edge) => self.invert(warp(edge)),
            Response::BandPass(low, high) => {
                let (low, high) = (warp(low), warp(high));
                self.each(|root| root * (high - low) / 2.0);
                self.split((low * high).sqrt());
                self.zeros.extend(vec![Root::ZERO; missing]);
                self.gain *= (high - low).powi(missing as i32);
            }
            Response::BandStop(low, high) => {
                let (low, high) = (warp(low), warp(high));
                self.invert((high - low) / 2.0);
                self.split((low * high).sqrt());
            }
        }
    }

    fn sample(&mut self) {
        let missing = self.missing_zeros();
        self.gain *= (product(&self.zeros, 1.0) / product(&self.poles, 1.0)).re;
        self.each(|root| (1.0 + root) / (1.0 - root));
        self.zeros.extend(vec![Root::from(-1.0); missing]);
    }
}

/// Groups roots into real quadratics, each with the pair it came from.
fn quadratics(roots: &[Root]) -> Vec<(Root, [f64; 2])> {
    let is_real = |root: &Root| root.im.abs() <= root.norm().max(1.0) * 1.0e-9;
    let mut reals: Vec<f64> = roots
        .iter()
        .filter(|root| is_real(root))
        .map(|root| root.re)
        .collect();
    reals.sort_by(f64::total_cmp);
    let complex = roots.iter().filter(|root| !is_real(root) && root.im > 0.0);
    let mut found: Vec<_> = complex
        .map(|root| (*root, [-2.0 * root.re, root.norm_sqr()]))
        .collect();
    let (low, high) = reals.split_at(reals.len() / 2);
    let high = high.iter().rev();
    let low = low.iter().map(|root| Some(*root)).chain([None]);
    for (high, low) in high.zip(low) {
        found.push(match low {
            Some(low) => (Root::from(*high), [-(low + high), low * high]),
            None => (Root::from(*high), [-high, 0.0]),
        });
    }
    found
}

fn check(name: &'static str, value: f64, is_valid: bool) -> Result<(), DspError> {
    if is_valid {
        Ok(())
    } else {
        Err(DspError::Parameter { name, value })
    }
}

/// Designs a filter as second-order sections.
///
/// `order` goes from 1 to 20 and sets how steep the slope is. Band filters use it for each side.
pub fn design(
    family: Family,
    order: usize,
    response: Response,
    sample_rate: f64,
) -> Result<Vec<BiquadCoefficients>, DspError> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(DspError::SampleRate(sample_rate));
    }
    check("order", order as f64, (1..=MOST_ORDER).contains(&order))?;
    let edge = |value: f64| check("frequency", value, value > 0.0 && value < sample_rate / 2.0);
    match response {
        Response::LowPass(value) | Response::HighPass(value) => edge(value)?,
        Response::BandPass(low, high) | Response::BandStop(low, high) => {
            edge(low)?;
            edge(high)?;
            check("upper frequency", high, low < high)?;
        }
    }
    let ripple = |value: f64| check("ripple", value, (0.001..=12.0).contains(&value));
    let attenuation = |value: f64| check("attenuation", value, (13.0..=200.0).contains(&value));
    match family {
        Family::Butterworth => {}
        Family::Chebyshev1 { ripple: value } => ripple(value)?,
        Family::Chebyshev2 { attenuation: value } => attenuation(value)?,
        Family::Elliptic {
            ripple: pass,
            attenuation: stop,
        } => {
            ripple(pass)?;
            attenuation(stop)?;
        }
    }
    let mut roots = prototype(family, order);
    roots.shape(response, sample_rate);
    roots.sample();
    let mut zeros = quadratics(&roots.zeros);
    let mut poles = quadratics(&roots.poles);
    poles.sort_by(|left, right| right.0.norm_sqr().total_cmp(&left.0.norm_sqr()));
    let gain = roots.gain.abs().powf(1.0 / poles.len() as f64);
    let mut sections = Vec::with_capacity(poles.len());
    for (pole, [a1, a2]) in poles {
        let distance = |zero: &(Root, [f64; 2])| (zero.0 - pole).norm_sqr();
        let nearest = (0..zeros.len())
            .min_by(|left, right| distance(&zeros[*left]).total_cmp(&distance(&zeros[*right])));
        let [b1, b2] = nearest.map_or([0.0; 2], |index| zeros.swap_remove(index).1);
        sections.push(BiquadCoefficients {
            b0: gain,
            b1: gain * b1,
            b2: gain * b2,
            a1,
            a2,
        });
    }
    if let Some(first) = sections.first_mut().filter(|_| roots.gain < 0.0) {
        (first.b0, first.b1, first.b2) = (-first.b0, -first.b1, -first.b2);
    }
    sections.reverse();
    Ok(sections)
}

/// Second-order sections that run one after another, as [`design`] makes them.
#[derive(Clone, Debug)]
pub struct Cascade(Vec<Biquad>);

impl Cascade {
    pub fn new(sections: &[BiquadCoefficients]) -> Self {
        Self(sections.iter().copied().map(Biquad::new).collect())
    }

    /// Fades to another design without allocating.
    ///
    /// # Panics
    ///
    /// Panics if the number of sections differs.
    pub fn set_sections(&mut self, sections: &[BiquadCoefficients]) {
        assert_eq!(sections.len(), self.0.len());
        for (filter, section) in self.0.iter_mut().zip(sections) {
            filter.set_coefficients(*section);
        }
    }
}

impl<S: Sample> Processor<S> for Cascade {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.0
            .iter_mut()
            .try_for_each(|filter| Processor::<S>::prepare(filter, spec))
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        context.block();
        for filter in &mut self.0 {
            filter.process(context);
        }
    }

    fn reset(&mut self) {
        for filter in &mut self.0 {
            Processor::<S>::reset(filter);
        }
    }
}
