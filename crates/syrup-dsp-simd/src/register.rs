use core::ops::{Add, Div, Mul, Neg, Sub};

/// Several numbers that the processor calculates with at once.
///
/// Every processor gives the same results, except that [`Register::mul_add`] rounds once on some
/// and twice on others.
pub trait Register<T>:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// How many numbers one register holds.
    const LANES: usize;

    fn splat(value: T) -> Self;

    /// Reads the first [`Register::LANES`] numbers. Panics if there are fewer.
    fn load(values: &[T]) -> Self;

    /// Writes the first [`Register::LANES`] numbers. Panics if there is less room.
    fn store(self, values: &mut [T]);

    /// `self * factor + offset`
    fn mul_add(self, factor: Self, offset: Self) -> Self;

    fn sqrt(self) -> Self;

    /// Takes `yes` where this is less than `limit`, and `no` everywhere else and for NaN.
    fn if_less(self, limit: Self, yes: Self, no: Self) -> Self;

    /// The sum of all lanes.
    fn sum(self) -> T;

    #[inline(always)]
    fn min(self, other: Self) -> Self {
        self.if_less(other, self, other)
    }

    #[inline(always)]
    fn max(self, other: Self) -> Self {
        other.if_less(self, self, other)
    }

    fn abs(self) -> Self;
}

/// A calculation that runs with the widest registers of the processor. See [`Level::run`].
///
/// Mark [`Kernel::run`] and what it calls as `#[inline(always)]`, or it runs slowly.
pub trait Kernel {
    type Output;

    fn run<S: Register<f32>, D: Register<f64>>(self) -> Self::Output;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Scalar,
    #[cfg(target_arch = "aarch64")]
    Neon,
    #[cfg(target_arch = "x86_64")]
    Sse2,
    #[cfg(target_arch = "x86_64")]
    Avx2,
}

/// A set of registers that this processor has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level(Kind);

impl Level {
    /// Ordinary numbers in small arrays, which work on every processor.
    pub const SCALAR: Self = Self(Kind::Scalar);

    /// The fastest registers of this processor. The first call looks them up and later calls
    /// remember them.
    #[inline]
    pub fn best() -> Self {
        #[cfg(target_arch = "aarch64")]
        return Self(Kind::Neon);
        #[cfg(target_arch = "x86_64")]
        return if has_avx2() {
            Self(Kind::Avx2)
        } else {
            Self(Kind::Sse2)
        };
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        return Self::SCALAR;
    }

    /// Every level that this processor has, from the slowest to the fastest.
    pub fn all() -> impl Iterator<Item = Self> {
        let levels = [
            Some(Self::SCALAR),
            #[cfg(target_arch = "aarch64")]
            Some(Self(Kind::Neon)),
            #[cfg(target_arch = "x86_64")]
            Some(Self(Kind::Sse2)),
            #[cfg(target_arch = "x86_64")]
            has_avx2().then_some(Self(Kind::Avx2)),
        ];
        levels.into_iter().flatten()
    }

    #[inline]
    pub fn run<K: Kernel>(self, kernel: K) -> K::Output {
        match self.0 {
            Kind::Scalar => kernel.run::<scalar::Single, scalar::Double>(),
            #[cfg(target_arch = "aarch64")]
            Kind::Neon => kernel.run::<neon::Single, neon::Double>(),
            #[cfg(target_arch = "x86_64")]
            Kind::Sse2 => kernel.run::<sse2::Single, sse2::Double>(),
            #[cfg(target_arch = "x86_64")]
            // SAFETY: only `has_avx2` leads to this level, and it found both features.
            Kind::Avx2 => unsafe { run_avx2(kernel) },
        }
    }
}

impl Default for Level {
    fn default() -> Self {
        Self::best()
    }
}

#[cfg(target_arch = "x86_64")]
#[inline]
fn has_avx2() -> bool {
    std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
}

/// # Safety
///
/// The processor must have AVX2 and FMA.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn run_avx2<K: Kernel>(kernel: K) -> K::Output {
    kernel.run::<avx2::Single, avx2::Double>()
}

macro_rules! operators {
    ($name:ident: $($trait:ident $method:ident $function:expr;)*) => {$(
        impl core::ops::$trait for $name {
            type Output = Self;

            #[inline(always)]
            fn $method(self, other: Self) -> Self {
                Self($function(self.0, other.0))
            }
        }
    )*};
}

mod scalar {
    use core::array::from_fn;

    use super::Register;

    macro_rules! register {
        ($name:ident, $number:ty, $lanes:literal) => {
            #[derive(Clone, Copy)]
            pub struct $name([$number; $lanes]);

            type Lanes = [$number; $lanes];

            operators! { $name:
                Add add |a: Lanes, b: Lanes| from_fn(|lane| a[lane] + b[lane]);
                Sub sub |a: Lanes, b: Lanes| from_fn(|lane| a[lane] - b[lane]);
                Mul mul |a: Lanes, b: Lanes| from_fn(|lane| a[lane] * b[lane]);
                Div div |a: Lanes, b: Lanes| from_fn(|lane| a[lane] / b[lane]);
            }

            impl core::ops::Neg for $name {
                type Output = Self;

                #[inline(always)]
                fn neg(self) -> Self {
                    Self(self.0.map(|value| -value))
                }
            }

            impl Register<$number> for $name {
                const LANES: usize = $lanes;

                #[inline(always)]
                fn splat(value: $number) -> Self {
                    Self([value; $lanes])
                }

                #[inline(always)]
                fn load(values: &[$number]) -> Self {
                    let values = &values[..$lanes];
                    Self(from_fn(|lane| values[lane]))
                }

                #[inline(always)]
                fn store(self, values: &mut [$number]) {
                    values[..$lanes].copy_from_slice(&self.0);
                }

                #[inline(always)]
                fn mul_add(self, factor: Self, offset: Self) -> Self {
                    self * factor + offset
                }

                #[inline(always)]
                fn sqrt(self) -> Self {
                    Self(self.0.map(<$number>::sqrt))
                }

                #[inline(always)]
                fn if_less(self, limit: Self, yes: Self, no: Self) -> Self {
                    Self(from_fn(|lane| {
                        if self.0[lane] < limit.0[lane] {
                            yes.0[lane]
                        } else {
                            no.0[lane]
                        }
                    }))
                }

                #[inline(always)]
                fn sum(self) -> $number {
                    self.0.iter().sum()
                }

                #[inline(always)]
                fn abs(self) -> Self {
                    Self(self.0.map(<$number>::abs))
                }
            }
        };
    }

    mod single {
        use super::*;
        register!(Single, f32, 4);
    }
    mod double {
        use super::*;
        register!(Double, f64, 2);
    }
    pub use double::Double;
    pub use single::Single;
}

/// Builds a register from the instructions of one processor.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
macro_rules! native {
    (
        $name:ident, $number:ty, $lanes:literal, $inner:ty,
        $splat:ident, $load:ident, $store:ident, $add:ident, $sub:ident, $mul:ident, $div:ident,
        $sqrt:ident, neg $neg:expr, abs $abs:expr, mul_add $mul_add:expr, if_less $if_less:expr
    ) => {
        #[derive(Clone, Copy)]
        pub struct $name($inner);

        operators! { $name:
            // SAFETY: only `Level::run` hands out this type, on a processor that has it.
            Add add |a, b| unsafe { $add(a, b) };
            // SAFETY: as for `add`.
            Sub sub |a, b| unsafe { $sub(a, b) };
            // SAFETY: as for `add`.
            Mul mul |a, b| unsafe { $mul(a, b) };
            // SAFETY: as for `add`.
            Div div |a, b| unsafe { $div(a, b) };
        }

        impl core::ops::Neg for $name {
            type Output = Self;

            #[inline(always)]
            fn neg(self) -> Self {
                // SAFETY: as for `add`.
                Self(unsafe { $neg(self.0) })
            }
        }

        impl Register<$number> for $name {
            const LANES: usize = $lanes;

            #[inline(always)]
            fn splat(value: $number) -> Self {
                // SAFETY: as for `add`.
                Self(unsafe { $splat(value) })
            }

            #[inline(always)]
            fn load(values: &[$number]) -> Self {
                let values = &values[..$lanes];
                // SAFETY: as for `add`, and the slice holds every lane. The load needs no alignment.
                Self(unsafe { $load(values.as_ptr()) })
            }

            #[inline(always)]
            fn store(self, values: &mut [$number]) {
                let values = &mut values[..$lanes];
                // SAFETY: as for `load`.
                unsafe { $store(values.as_mut_ptr(), self.0) };
            }

            #[inline(always)]
            fn mul_add(self, factor: Self, offset: Self) -> Self {
                // SAFETY: as for `add`.
                Self(unsafe { $mul_add(self.0, factor.0, offset.0) })
            }

            #[inline(always)]
            fn sqrt(self) -> Self {
                // SAFETY: as for `add`.
                Self(unsafe { $sqrt(self.0) })
            }

            #[inline(always)]
            fn if_less(self, limit: Self, yes: Self, no: Self) -> Self {
                // SAFETY: as for `add`.
                Self(unsafe { $if_less(self.0, limit.0, yes.0, no.0) })
            }

            #[inline(always)]
            fn sum(self) -> $number {
                let mut lanes = [0.0; $lanes];
                self.store(&mut lanes);
                lanes.iter().sum()
            }

            #[inline(always)]
            fn abs(self) -> Self {
                // SAFETY: as for `add`.
                Self(unsafe { $abs(self.0) })
            }
        }
    };
}

#[cfg(target_arch = "aarch64")]
mod neon {
    use core::arch::aarch64::*;

    use super::Register;

    native!(
        Single,
        f32,
        4,
        float32x4_t,
        vdupq_n_f32,
        vld1q_f32,
        vst1q_f32,
        vaddq_f32,
        vsubq_f32,
        vmulq_f32,
        vdivq_f32,
        vsqrtq_f32,
        neg | a | vnegq_f32(a),
        abs | a | vabsq_f32(a),
        mul_add | a,
        b,
        c | vfmaq_f32(c, a, b),
        if_less | a,
        b,
        yes,
        no | vbslq_f32(vcltq_f32(a, b), yes, no)
    );
    native!(
        Double,
        f64,
        2,
        float64x2_t,
        vdupq_n_f64,
        vld1q_f64,
        vst1q_f64,
        vaddq_f64,
        vsubq_f64,
        vmulq_f64,
        vdivq_f64,
        vsqrtq_f64,
        neg | a | vnegq_f64(a),
        abs | a | vabsq_f64(a),
        mul_add | a,
        b,
        c | vfmaq_f64(c, a, b),
        if_less | a,
        b,
        yes,
        no | vbslq_f64(vcltq_f64(a, b), yes, no)
    );
}

#[cfg(target_arch = "x86_64")]
mod sse2 {
    use core::arch::x86_64::*;

    use super::Register;

    native!(
        Single,
        f32,
        4,
        __m128,
        _mm_set1_ps,
        _mm_loadu_ps,
        _mm_storeu_ps,
        _mm_add_ps,
        _mm_sub_ps,
        _mm_mul_ps,
        _mm_div_ps,
        _mm_sqrt_ps,
        neg | a | _mm_xor_ps(a, _mm_set1_ps(-0.0)),
        abs | a | _mm_andnot_ps(_mm_set1_ps(-0.0), a),
        mul_add | a,
        b,
        c | _mm_add_ps(_mm_mul_ps(a, b), c),
        if_less | a,
        b,
        yes,
        no | {
            let mask = _mm_cmplt_ps(a, b);
            _mm_or_ps(_mm_and_ps(mask, yes), _mm_andnot_ps(mask, no))
        }
    );
    native!(
        Double,
        f64,
        2,
        __m128d,
        _mm_set1_pd,
        _mm_loadu_pd,
        _mm_storeu_pd,
        _mm_add_pd,
        _mm_sub_pd,
        _mm_mul_pd,
        _mm_div_pd,
        _mm_sqrt_pd,
        neg | a | _mm_xor_pd(a, _mm_set1_pd(-0.0)),
        abs | a | _mm_andnot_pd(_mm_set1_pd(-0.0), a),
        mul_add | a,
        b,
        c | _mm_add_pd(_mm_mul_pd(a, b), c),
        if_less | a,
        b,
        yes,
        no | {
            let mask = _mm_cmplt_pd(a, b);
            _mm_or_pd(_mm_and_pd(mask, yes), _mm_andnot_pd(mask, no))
        }
    );
}

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use core::arch::x86_64::*;

    use super::Register;

    native!(
        Single,
        f32,
        8,
        __m256,
        _mm256_set1_ps,
        _mm256_loadu_ps,
        _mm256_storeu_ps,
        _mm256_add_ps,
        _mm256_sub_ps,
        _mm256_mul_ps,
        _mm256_div_ps,
        _mm256_sqrt_ps,
        neg | a | _mm256_xor_ps(a, _mm256_set1_ps(-0.0)),
        abs | a | _mm256_andnot_ps(_mm256_set1_ps(-0.0), a),
        mul_add | a,
        b,
        c | _mm256_fmadd_ps(a, b, c),
        if_less | a,
        b,
        yes,
        no | _mm256_blendv_ps(no, yes, _mm256_cmp_ps::<_CMP_LT_OQ>(a, b))
    );
    native!(
        Double,
        f64,
        4,
        __m256d,
        _mm256_set1_pd,
        _mm256_loadu_pd,
        _mm256_storeu_pd,
        _mm256_add_pd,
        _mm256_sub_pd,
        _mm256_mul_pd,
        _mm256_div_pd,
        _mm256_sqrt_pd,
        neg | a | _mm256_xor_pd(a, _mm256_set1_pd(-0.0)),
        abs | a | _mm256_andnot_pd(_mm256_set1_pd(-0.0), a),
        mul_add | a,
        b,
        c | _mm256_fmadd_pd(a, b, c),
        if_less | a,
        b,
        yes,
        no | _mm256_blendv_pd(no, yes, _mm256_cmp_pd::<_CMP_LT_OQ>(a, b))
    );
}
