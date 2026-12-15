//! Zodiac glass themes.
//!
//! A zodiac theme is a color layer over the four glass materials: `Config::glass_preset` picks the
//! material, `Config::zodiac` picks the sign (or none). The sign recolors the capsule body and rim
//! and sets a matching accent color. Album-art tint (Ambient Glow) still mixes in, but only
//! lightly, so the sign stays recognizable.
//!
//! Adding a sign = one `ZodiacTheme` entry in `THEMES` + its i18n label.

pub type Rgb = (f32, f32, f32);

pub struct ZodiacTheme {
    /// Sign id persisted in config.json (`zodiac`).
    pub id: &'static str,
    /// Fire / Earth / Air / Water. Shared look-and-feel hooks key off this later.
    #[allow(dead_code)]
    pub element: Element,
    /// Glass body gradient: lit top edge, deep core, warm bottom bounce.
    pub top: Rgb,
    pub mid: Rgb,
    pub bot: Rgb,
    /// Light color used for sheen, caustics and rim refraction.
    pub glow: Rgb,
    /// Accent applied to sliders, spectrum and highlights when the theme is picked.
    pub accent: &'static str,
    /// The sign's constellation, drawn faintly inside the expanded island.
    pub constellation: Constellation,
}

/// Stars in a unit box: x in 0..=1 (east on the left, as on a sky chart),
/// y in 0..=`aspect`, plus apparent magnitude (lower = brighter = bigger dot).
pub struct Constellation {
    /// Smallest star core radius, in the same units as `fit`'s output. 0.9 for most signs; a sign
    /// made only of faint stars (Cancer) raises it so its dots don't vanish on light glass.
    pub min_core: f32,
    pub aspect: f32,
    pub stars: &'static [(f32, f32, f32)],
    pub lines: &'static [(usize, usize)],
}

impl Constellation {
    /// Fits the figure into a box centered on (`cx`, `cy`) with at most `max_w` × `max_h`,
    /// returning star positions, core radii and halo radii in the same units.
    ///
    /// Sizes follow magnitude, but a star never claims more than its share of the gap to its
    /// nearest neighbour, so tight groups (the Hyades V in Taurus) stay separate dots at small
    /// sizes instead of merging into one smear. Spread-out figures are unaffected.
    pub fn fit(&self, cx: f32, cy: f32, max_w: f32, max_h: f32) -> Vec<(f32, f32, f32, f32)> {
        let w = max_w.min(max_h / self.aspect).max(0.0);
        let h = w * self.aspect;
        let (x0, y0) = (cx - w * 0.5, cy - h * 0.5);
        let pos: Vec<(f32, f32)> = self.stars.iter().map(|&(x, y, _)| (x0 + x * w, y0 + y * w)).collect();
        self.stars
            .iter()
            .enumerate()
            .map(|(i, &(_, _, mag))| {
                let (px, py) = pos[i];
                let near = pos
                    .iter()
                    .enumerate()
                    .filter(|&(j, _)| j != i)
                    .map(|(_, &(qx, qy))| (qx - px).hypot(qy - py))
                    .fold(f32::INFINITY, f32::min);
                // mag 1.3 (Regulus) -> 2.2, mag 4 -> ~1.0
                let r = (2.8 - mag * 0.45).clamp(self.min_core, 2.3);
                let core = r.min((near * 0.36).max(self.min_core));
                let halo = (r * 2.6).min((near * 0.55).max(core * 1.3));
                (px, py, core, halo)
            })
            .collect()
    }
}

// Aries: 41 Ari, Hamal, Sheratan, Mesarthim.
const ARIES_STARS: [(f32, f32, f32); 4] = [
    (0.000, 0.000, 3.6),
    (0.758, 0.295, 2.0),
    (0.980, 0.500, 2.6),
    (1.000, 0.620, 3.9),
];
const ARIES_LINES: [(usize, usize); 3] = [(0, 1), (1, 2), (2, 3)];

// Leo: the Sickle (Regulus, Eta, Algieba, Adhafera, Rasalas, Epsilon)
// and the hindquarters (Zosma, Chertan, Denebola).
const LEO_STARS: [(f32, f32, f32); 9] = [
    (0.817, 0.482, 1.35), // 0 Regulus
    (0.826, 0.317, 3.5),  // 1 Eta
    (0.723, 0.212, 2.0),  // 2 Algieba
    (0.750, 0.089, 3.4),  // 3 Adhafera
    (0.944, 0.000, 3.9),  // 4 Rasalas
    (1.000, 0.077, 3.0),  // 5 Epsilon
    (0.283, 0.188, 2.6),  // 6 Zosma
    (0.282, 0.363, 3.3),  // 7 Chertan
    (0.000, 0.393, 2.1),  // 8 Denebola
];
const LEO_LINES: [(usize, usize); 10] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (4, 5),
    (2, 6),
    (6, 8),
    (8, 7),
    (7, 0),
    (6, 7),
];

// Coordinates below: J2000 RA/Dec and V magnitude from SIMBAD (Hipparcos), gnomonic projection
// around the figure's centre, east on the left, normalized to a unit-wide box. Stick figures follow
// the IAU / Sky & Telescope charts. Generator: docs/zodiac/design/phase-1.html lists the same data.

// Aquarius: the stream from Sadalsuud through Sadalmelik and Ancha down to Skat,
// with the Water Jar (Sadachbia, Zeta, Eta, Pi) as a small Y.
const AQUARIUS_STARS: [(f32, f32, f32); 12] = [
    (1.000, 0.308, 3.77), // 0 Epsilon (Albali)
    (0.687, 0.186, 2.90), // 1 Beta (Sadalsuud)
    (0.460, 0.045, 2.95), // 2 Alpha (Sadalmelik)
    (0.356, 0.073, 3.84), // 3 Gamma (Sadachbia)
    (0.309, 0.037, 3.65), // 4 Zeta
    (0.266, 0.039, 4.04), // 5 Eta
    (0.332, 0.000, 4.66), // 6 Pi
    (0.387, 0.240, 4.16), // 7 Theta (Ancha)
    (0.154, 0.236, 3.73), // 8 Lambda
    (0.144, 0.456, 3.27), // 9 Delta (Skat)
    (0.009, 0.198, 4.22), // 10 Phi
    (0.000, 0.280, 4.21), // 11 Psi1
];
const AQUARIUS_LINES: [(usize, usize); 11] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (4, 5),
    (4, 6),
    (2, 7),
    (7, 8),
    (8, 9),
    (8, 10),
    (10, 11),
];

// Pisces: the northern fish (Tau, Upsilon, Phi, Chi), the cord through Alpherg down to the knot
// at Alrescha and back west to the Circlet (Iota, Theta, Gamma, Kappa, Lambda).
const PISCES_STARS: [(f32, f32, f32); 16] = [
    (0.328, 0.000, 4.51), // 0 Tau
    (0.284, 0.069, 4.74), // 1 Upsilon
    (0.313, 0.138, 4.67), // 2 Phi
    (0.324, 0.224, 4.66), // 3 Chi
    (0.206, 0.353, 3.62), // 4 Eta (Alpherg)
    (0.115, 0.495, 4.26), // 5 Omicron
    (0.000, 0.648, 3.82), // 6 Alpha (Alrescha)
    (0.135, 0.584, 4.44), // 7 Nu
    (0.365, 0.532, 4.27), // 8 Epsilon
    (0.447, 0.539, 4.43), // 9 Delta
    (0.732, 0.553, 4.01), // 10 Omega
    (0.850, 0.580, 4.13), // 11 Iota
    (0.924, 0.560, 4.27), // 12 Theta
    (1.000, 0.634, 3.69), // 13 Gamma
    (0.939, 0.686, 4.94), // 14 Kappa
    (0.842, 0.674, 4.49), // 15 Lambda
];
const PISCES_LINES: [(usize, usize); 17] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 0),
    (3, 4),
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 8),
    (8, 9),
    (9, 10),
    (10, 11),
    (11, 12),
    (12, 13),
    (13, 14),
    (14, 15),
    (15, 11),
];

// Coordinates below: Hipparcos main catalogue (VizieR I/239/hip_main) RA/Dec ICRS and Vmag,
// same projection as above. Generator data and star list: docs/zodiac/design/phase-2.html.

// Taurus: the horns from Elnath through Tau to Ain and from Aldebaran to Zeta, the Hyades V
// (Gamma, Delta1, Ain, Theta2, Aldebaran) at true scale, the forelegs Gamma -> Lambda -> Xi / Omicron.
// The Pleiades are Alcyone alone, unlinked, as on the IAU chart.
const TAURUS_STARS: [(f32, f32, f32); 12] = [
    (0.447, 0.392, 0.87), // 0 Alpha (Aldebaran)
    (0.104, 0.000, 1.65), // 1 Beta (Elnath)
    (0.000, 0.226, 2.97), // 2 Zeta (Tianguan)
    (0.500, 0.412, 3.40), // 3 Theta2 (Chamukuy)
    (0.565, 0.419, 3.65), // 4 Gamma (Prima Hyadum)
    (0.542, 0.361, 3.77), // 5 Delta1 (Secunda Hyadum)
    (0.500, 0.311, 3.53), // 6 Epsilon (Ain)
    (0.404, 0.196, 4.27), // 7 Tau
    (0.710, 0.512, 3.41), // 8 Lambda
    (0.979, 0.588, 3.73), // 9 Xi
    (1.000, 0.610, 3.61), // 10 Omicron
    (0.789, 0.149, 2.85), // 11 Eta (Alcyone, Pleiades)
];
const TAURUS_LINES: [(usize, usize); 10] = [
    (1, 7),
    (7, 6),
    (6, 5),
    (5, 4),
    (4, 3),
    (3, 0),
    (0, 2),
    (4, 8),
    (8, 9),
    (8, 10),
];

// Gemini, full figure: Castor's body (Castor, Tau, Mebsuta, Tejat, Propus) with Theta and Nu,
// Pollux's body (Pollux, Upsilon, Wasat, Mekbuda, Alhena) with Kappa and Lambda -> Alzirr,
// the twins joined hand to hand through Iota. Taller than wide (aspect 1.03).
const GEMINI_STARS: [(f32, f32, f32); 16] = [
    (0.133, 0.089, 1.58), // 0 Alpha (Castor)
    (0.004, 0.269, 1.16), // 1 Beta (Pollux)
    (0.376, 0.183, 4.41), // 2 Tau
    (0.566, 0.000, 3.60), // 3 Theta
    (0.668, 0.429, 3.06), // 4 Epsilon (Mebsuta)
    (0.846, 0.661, 4.13), // 5 Nu
    (0.908, 0.545, 2.87), // 6 Mu (Tejat)
    (1.000, 0.539, 3.31), // 7 Eta (Propus)
    (0.217, 0.296, 3.78), // 8 Iota
    (0.103, 0.333, 4.06), // 9 Upsilon
    (0.000, 0.448, 3.57), // 10 Kappa
    (0.267, 0.580, 3.50), // 11 Delta (Wasat)
    (0.446, 0.652, 4.01), // 12 Zeta (Mekbuda)
    (0.753, 0.851, 1.93), // 13 Gamma (Alhena)
    (0.282, 0.845, 3.58), // 14 Lambda
    (0.669, 1.026, 3.35), // 15 Xi (Alzirr)
];
const GEMINI_LINES: [(usize, usize); 15] = [
    (0, 2),
    (2, 3),
    (2, 4),
    (4, 5),
    (4, 6),
    (6, 7),
    (2, 8),
    (8, 9),
    (1, 9),
    (9, 10),
    (9, 11),
    (11, 12),
    (12, 13),
    (11, 14),
    (14, 15),
];

// Cancer: the upside-down Y. Tarf up to Asellus Australis, on through Asellus Borealis to Iota, and
// Asellus Australis out to Acubens; Praesepe (M44, NGC 2632 centre 08h40.4m +19d40m, integrated
// V ~3.7) as one unlinked dot, like the Pleiades in Taurus. The real figure is 1.9× taller than wide,
// so it is turned 90° counter-clockwise (north on the left), as the sign looks when rising in the
// east; every other sign keeps north up.
const CANCER_STARS: [(f32, f32, f32); 6] = [
    (1.000, 0.000, 3.53), // 0 Beta (Tarf)
    (0.543, 0.353, 3.94), // 1 Delta (Asellus Australis)
    (0.375, 0.335, 4.66), // 2 Gamma (Asellus Borealis)
    (0.000, 0.371, 4.03), // 3 Iota
    (0.861, 0.529, 4.26), // 4 Alpha (Acubens)
    (0.466, 0.301, 3.70), // 5 Praesepe (M44)
];
const CANCER_LINES: [(usize, usize); 4] = [(0, 1), (1, 2), (2, 3), (1, 4)];

// Virgo: the head (Nu, Omicron), Zavijava -> Zaniah -> Porrima -> Minelauva -> Vindemiatrix,
// Porrima -> Theta -> Spica, Minelauva -> Heze -> Spica, Heze -> Tau -> 109 Vir, Heze -> Syrma -> Mu,
// Spica -> Kappa -> Lambda.
const VIRGO_STARS: [(f32, f32, f32); 16] = [
    (0.452, 0.471, 0.98), // 0 Alpha (Spica)
    (0.970, 0.194, 3.59), // 1 Beta (Zavijava)
    (0.681, 0.265, 2.74), // 2 Gamma (Porrima)
    (0.607, 0.162, 3.39), // 3 Delta (Minelauva)
    (0.573, 0.000, 2.85), // 4 Epsilon (Vindemiatrix)
    (0.402, 0.247, 3.38), // 5 Zeta (Heze)
    (0.800, 0.249, 3.89), // 6 Eta (Zaniah)
    (0.531, 0.351, 4.38), // 7 Theta
    (1.000, 0.085, 4.04), // 8 Nu
    (0.885, 0.040, 4.12), // 9 Omicron
    (0.257, 0.201, 4.23), // 10 Tau
    (0.000, 0.191, 3.73), // 11 109 Vir
    (0.178, 0.365, 4.07), // 12 Iota (Syrma)
    (0.021, 0.362, 3.87), // 13 Mu (Rijl al Awwa)
    (0.196, 0.458, 4.18), // 14 Kappa
    (0.162, 0.530, 4.52), // 15 Lambda
];
const VIRGO_LINES: [(usize, usize); 16] = [
    (8, 9),
    (8, 1),
    (1, 6),
    (6, 2),
    (2, 3),
    (3, 4),
    (2, 7),
    (7, 0),
    (3, 5),
    (5, 0),
    (5, 10),
    (10, 11),
    (5, 12),
    (12, 13),
    (0, 14),
    (14, 15),
];

// Libra: the beam triangle Zubenelgenubi - Zubeneschamali - Zubenelakrab, the pans hanging down to
// Brachium and to Upsilon / Tau, Theta off Zubeneschamali. North up (aspect 1.36, ~22 px wide in
// the island); kept upright for now, 2026-12-15.
const LIBRA_STARS: [(f32, f32, f32); 7] = [
    (1.000, 0.454, 2.75), // 0 Alpha2 (Zubenelgenubi)
    (0.587, 0.000, 2.61), // 1 Beta (Zubeneschamali)
    (0.289, 0.363, 3.91), // 2 Gamma (Zubenelakrab)
    (0.773, 1.059, 3.25), // 3 Sigma (Brachium)
    (0.284, 1.248, 3.60), // 4 Upsilon
    (0.262, 1.360, 3.66), // 5 Tau
    (0.000, 0.500, 4.13), // 6 Theta
];
const LIBRA_LINES: [(usize, usize); 7] = [(0, 1), (1, 2), (2, 0), (0, 3), (2, 4), (4, 5), (1, 6)];

// Scorpius: the claws Jabbah - Acrab - Dschubba - Fang - Rho, the body Dschubba - Alniyat - Antares -
// Paikauhale - Larawag, the tail Xamidimura - Zeta2 - Eta - Sargas - Iota1 - Kappa - Shaula - Lesath.
const SCORPIO_STARS: [(f32, f32, f32); 17] = [
    (0.691, 0.301, 1.06), // 0 Alpha (Antares)
    (0.960, 0.020, 2.56), // 1 Beta1 (Acrab)
    (1.000, 0.152, 2.29), // 2 Delta (Dschubba)
    (0.996, 0.310, 2.89), // 3 Pi (Fang)
    (0.999, 0.449, 3.87), // 4 Rho
    (0.892, 0.000, 4.00), // 5 Nu (Jabbah)
    (0.775, 0.269, 2.90), // 6 Sigma (Alniyat)
    (0.625, 0.377, 2.82), // 7 Tau (Paikauhale)
    (0.487, 0.638, 2.29), // 8 Epsilon (Larawag)
    (0.472, 0.802, 3.00), // 9 Mu1 (Xamidimura)
    (0.449, 0.993, 3.62), // 10 Zeta2
    (0.308, 1.038, 3.32), // 11 Eta
    (0.102, 1.047, 1.86), // 12 Theta (Sargas)
    (0.000, 0.931, 2.99), // 13 Iota1
    (0.038, 0.875, 2.39), // 14 Kappa
    (0.107, 0.780, 1.62), // 15 Lambda (Shaula)
    (0.133, 0.786, 2.70), // 16 Upsilon (Lesath)
];
const SCORPIO_LINES: [(usize, usize); 16] = [
    (5, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (2, 6),
    (6, 0),
    (0, 7),
    (7, 8),
    (8, 9),
    (9, 10),
    (10, 11),
    (11, 12),
    (12, 13),
    (13, 14),
    (14, 15),
    (15, 16),
];

// Sagittarius, the Teapot: spout Alnasl - Kaus Media - Kaus Australis, lid Kaus Media - Kaus Borealis -
// Phi, body Kaus Media - Phi - Ascella - Kaus Australis, handle Phi - Nunki - Tau - Ascella. Hipparcos
// (VizieR I/239) HIP 90185 89931 88635 90496 92041 92855 93864 93506, gnomonic, east left.
const SAGITTARIUS_STARS: [(f32, f32, f32); 8] = [
    (0.693, 0.673, 1.79), // 0 Epsilon (Kaus Australis)
    (0.755, 0.333, 2.72), // 1 Delta (Kaus Media)
    (1.000, 0.391, 2.98), // 2 Gamma2 (Alnasl)
    (0.650, 0.000, 2.82), // 3 Lambda (Kaus Borealis)
    (0.353, 0.116, 3.17), // 4 Phi
    (0.191, 0.068, 2.05), // 5 Sigma (Nunki)
    (0.000, 0.180, 3.32), // 6 Tau
    (0.081, 0.341, 2.60), // 7 Zeta (Ascella)
];
const SAGITTARIUS_LINES: [(usize, usize); 11] = [
    (2, 1),
    (2, 0),
    (1, 0),
    (1, 3),
    (3, 4),
    (1, 4),
    (4, 7),
    (7, 0),
    (4, 5),
    (5, 6),
    (6, 7),
];

// Capricornus, a closed arrowhead: north edge Algedi - Theta - Iota - Nashira - Deneb Algedi, south
// edge Dabih - Psi - Omega - 24 (A) - Zeta - Deneb Algedi. Hipparcos HIP 100064 100345 102485 102978
// 104234 105881 107556 106985 105515 104139, gnomonic, east left.
const CAPRICORN_STARS: [(f32, f32, f32); 10] = [
    (1.000, 0.000, 3.58), // 0 Alpha2 (Algedi)
    (0.959, 0.103, 3.05), // 1 Beta1 (Dabih)
    (0.663, 0.575, 4.13), // 2 Psi
    (0.602, 0.650, 4.12), // 3 Omega
    (0.445, 0.560, 4.49), // 4 24 Cap (A)
    (0.237, 0.445, 3.77), // 5 Zeta
    (0.000, 0.165, 2.85), // 6 Delta (Deneb Algedi)
    (0.080, 0.186, 3.69), // 7 Gamma (Nashira)
    (0.278, 0.188, 4.28), // 8 Iota
    (0.456, 0.204, 4.08), // 9 Theta
];
const CAPRICORN_LINES: [(usize, usize); 10] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 8),
    (8, 9),
    (9, 0),
];

/// One stroke command of a sign glyph, in a 24 × 24 box (y down).
/// `O` is a full circle (cx, cy, r) drawn as its own closed figure.
#[derive(Clone, Copy, Debug)]
pub enum G {
    M(f32, f32),
    L(f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    O(f32, f32, f32),
}

/// A path command after circles are expanded into cubic Béziers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathOp {
    Move(f32, f32),
    Line(f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

/// Expands a glyph into plain move / line / cubic ops (both renderers build paths from this).
pub fn glyph_ops(glyph: &[G]) -> Vec<PathOp> {
    const K: f32 = 0.552_284_8;
    let mut out = Vec::with_capacity(glyph.len() + 8);
    for &g in glyph {
        match g {
            G::M(x, y) => out.push(PathOp::Move(x, y)),
            G::L(x, y) => out.push(PathOp::Line(x, y)),
            G::C(a, b, c, d, e, f) => out.push(PathOp::Cubic(a, b, c, d, e, f)),
            G::O(cx, cy, r) => {
                let k = r * K;
                out.push(PathOp::Move(cx + r, cy));
                out.push(PathOp::Cubic(cx + r, cy + k, cx + k, cy + r, cx, cy + r));
                out.push(PathOp::Cubic(cx - k, cy + r, cx - r, cy + k, cx - r, cy));
                out.push(PathOp::Cubic(cx - r, cy - k, cx - k, cy - r, cx, cy - r));
                out.push(PathOp::Cubic(cx + k, cy - r, cx + r, cy - k, cx + r, cy));
                out.push(PathOp::Close);
            }
        }
    }
    out
}

/// A zodiac sign as the picker lists it: every sign has a glyph and dates, but only signs
/// with an entry in `THEMES` can be picked (the rest show as "coming soon").
pub struct ZodiacSign {
    pub id: &'static str,
    pub element: Element,
    /// (month, day) of the first and last day, tropical zodiac.
    pub start: (u8, u8),
    pub end: (u8, u8),
    pub glyph: &'static [G],
}

impl ZodiacSign {
    pub fn theme(&self) -> Option<(usize, &'static ZodiacTheme)> {
        theme(self.id)
    }
}

use G::{C, L, M, O};

/// All 12 signs in calendar order of their start date (Aquarius first).
#[rustfmt::skip]
pub const SIGNS: [ZodiacSign; 12] = [
    ZodiacSign {
        id: "aquarius",
        element: Element::Air,
        start: (1, 20),
        end: (2, 18),
        glyph: &[
            M(3.0, 10.0), L(6.5, 7.0), L(10.0, 10.0), L(13.5, 7.0), L(17.0, 10.0), L(20.5, 7.0),
            M(3.0, 17.0), L(6.5, 14.0), L(10.0, 17.0), L(13.5, 14.0), L(17.0, 17.0), L(20.5, 14.0),
        ],
    },
    ZodiacSign {
        id: "pisces",
        element: Element::Water,
        start: (2, 19),
        end: (3, 20),
        glyph: &[
            M(5.0, 3.0), C(10.0, 7.0, 10.0, 17.0, 5.0, 21.0),
            M(19.0, 3.0), C(14.0, 7.0, 14.0, 17.0, 19.0, 21.0),
            M(6.5, 12.0), L(17.5, 12.0),
        ],
    },
    ZodiacSign {
        id: "aries",
        element: Element::Fire,
        start: (3, 21),
        end: (4, 19),
        glyph: &[
            M(12.0, 21.0), L(12.0, 10.0), C(12.0, 4.0, 7.5, 2.5, 5.0, 4.5),
            C(3.0, 6.2, 3.8, 9.5, 6.2, 9.8),
            M(12.0, 10.0), C(12.0, 4.0, 16.5, 2.5, 19.0, 4.5),
            C(21.0, 6.2, 20.2, 9.5, 17.8, 9.8),
        ],
    },
    ZodiacSign {
        id: "taurus",
        element: Element::Earth,
        start: (4, 20),
        end: (5, 20),
        glyph: &[
            M(3.0, 3.5), C(4.5, 8.5, 8.5, 9.5, 12.0, 9.5), C(15.5, 9.5, 19.5, 8.5, 21.0, 3.5),
            O(12.0, 15.0, 5.5),
        ],
    },
    ZodiacSign {
        id: "gemini",
        element: Element::Air,
        start: (5, 21),
        end: (6, 20),
        glyph: &[
            M(4.5, 4.0), C(9.0, 5.6, 15.0, 5.6, 19.5, 4.0),
            M(4.5, 20.0), C(9.0, 18.4, 15.0, 18.4, 19.5, 20.0),
            M(9.0, 5.2), L(9.0, 18.8),
            M(15.0, 5.2), L(15.0, 18.8),
        ],
    },
    ZodiacSign {
        id: "cancer",
        element: Element::Water,
        start: (6, 21),
        end: (7, 22),
        glyph: &[
            O(7.0, 9.0, 3.0),
            M(7.0, 6.0), C(11.0, 3.5, 17.0, 3.8, 21.0, 7.5),
            O(17.0, 15.0, 3.0),
            M(17.0, 18.0), C(13.0, 20.5, 7.0, 20.2, 3.0, 16.5),
        ],
    },
    ZodiacSign {
        id: "leo",
        element: Element::Fire,
        start: (7, 23),
        end: (8, 22),
        glyph: &[
            O(7.0, 14.0, 3.5),
            M(10.5, 13.5), C(9.5, 8.0, 10.5, 3.0, 15.0, 3.0), C(19.5, 3.0, 20.5, 8.0, 17.5, 12.0),
            C(15.0, 15.5, 14.5, 18.0, 16.5, 20.0), C(18.0, 21.5, 20.5, 21.0, 21.0, 19.0),
        ],
    },
    ZodiacSign {
        id: "virgo",
        element: Element::Earth,
        start: (8, 23),
        end: (9, 22),
        glyph: &[
            M(3.0, 6.5), C(4.5, 5.0, 6.0, 5.5, 6.0, 8.0), L(6.0, 19.0),
            M(6.0, 8.0), C(6.0, 5.0, 10.0, 5.0, 10.0, 8.0), L(10.0, 19.0),
            M(10.0, 8.0), C(10.0, 5.0, 14.0, 5.0, 14.0, 8.0), L(14.0, 16.5),
            C(14.0, 19.5, 17.0, 21.0, 20.0, 19.0),
            M(14.0, 13.5), C(16.5, 10.5, 21.0, 11.0, 20.5, 15.0), C(20.0, 18.0, 17.0, 19.5, 13.5, 21.0),
        ],
    },
    ZodiacSign {
        id: "libra",
        element: Element::Air,
        start: (9, 23),
        end: (10, 22),
        glyph: &[
            M(3.0, 20.0), L(21.0, 20.0),
            M(3.0, 16.0), L(8.5, 16.0), C(6.8, 14.5, 6.2, 12.5, 6.6, 10.6),
            C(7.6, 6.0, 16.4, 6.0, 17.4, 10.6), C(17.8, 12.5, 17.2, 14.5, 15.5, 16.0), L(21.0, 16.0),
        ],
    },
    ZodiacSign {
        id: "scorpio",
        element: Element::Water,
        start: (10, 23),
        end: (11, 21),
        glyph: &[
            M(3.0, 6.5), C(4.5, 5.0, 6.0, 5.5, 6.0, 8.0), L(6.0, 19.0),
            M(6.0, 8.0), C(6.0, 5.0, 10.0, 5.0, 10.0, 8.0), L(10.0, 19.0),
            M(10.0, 8.0), C(10.0, 5.0, 14.0, 5.0, 14.0, 8.0), L(14.0, 17.0),
            C(14.0, 19.5, 16.5, 20.5, 19.5, 19.0),
            M(17.0, 16.5), L(19.8, 19.0), L(17.2, 21.5),
        ],
    },
    ZodiacSign {
        id: "sagittarius",
        element: Element::Fire,
        start: (11, 22),
        end: (12, 21),
        glyph: &[
            M(4.0, 20.0), L(20.0, 4.0),
            M(12.5, 4.0), L(20.0, 4.0), L(20.0, 11.5),
            M(7.5, 11.0), L(13.0, 16.5),
        ],
    },
    ZodiacSign {
        id: "capricorn",
        element: Element::Earth,
        start: (12, 22),
        end: (1, 19),
        glyph: &[
            M(3.0, 6.0), C(5.0, 6.0, 6.0, 8.0, 6.5, 10.0), L(8.5, 18.0), L(11.0, 7.5),
            C(11.8, 4.5, 13.5, 5.5, 13.5, 9.0), L(13.5, 14.5),
            O(17.1, 14.5, 3.6),
            M(13.5, 15.0), C(12.5, 18.5, 10.5, 20.5, 7.5, 21.0),
        ],
    },
];

pub fn sign(id: &str) -> Option<&'static ZodiacSign> {
    SIGNS.iter().find(|s| s.id == id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    Fire,
    Earth,
    Air,
    Water,
}

/// How much album-art color leaks into a zodiac glass when Ambient Glow is on.
pub const ART_MIX: f32 = 0.30;

pub const THEMES: [ZodiacTheme; 12] = [
    // Aries — cardinal fire: ember red, oxblood core, hot coral light.
    ZodiacTheme {
        id: "aries",
        element: Element::Fire,
        top: (0.62, 0.15, 0.10),
        mid: (0.20, 0.035, 0.045),
        bot: (0.48, 0.10, 0.06),
        glow: (1.00, 0.40, 0.26),
        accent: "#ff5a3c",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.62,
            stars: &ARIES_STARS,
            lines: &ARIES_LINES,
        },
    },
    // Leo — fixed fire: solar gold, burnt-umber core, warm amber light.
    ZodiacTheme {
        id: "leo",
        element: Element::Fire,
        top: (0.80, 0.56, 0.14),
        mid: (0.24, 0.15, 0.03),
        bot: (0.62, 0.40, 0.08),
        glow: (1.00, 0.78, 0.30),
        accent: "#f5b301",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.482,
            stars: &LEO_STARS,
            lines: &LEO_LINES,
        },
    },    // Aquarius — fixed air: ultramarine leaning violet (Uranus), deep indigo core, lavender light.
    // Chosen 2026-12-11 as variant A3 in docs/zodiac/design/phase-1.html.
    ZodiacTheme {
        id: "aquarius",
        element: Element::Air,
        top: (0.34, 0.36, 0.90),
        mid: (0.06, 0.05, 0.20),
        bot: (0.30, 0.24, 0.70),
        glow: (0.70, 0.70, 1.00),
        accent: "#8a8cff",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.456,
            stars: &AQUARIUS_STARS,
            lines: &AQUARIUS_LINES,
        },
    },
    // Pisces — mutable water: "twin tide", teal above and deep lavender below, like the two fish
    // swimming opposite ways. Chosen 2026-12-11 as variant P3.
    ZodiacTheme {
        id: "pisces",
        element: Element::Water,
        top: (0.22, 0.66, 0.66),
        mid: (0.05, 0.09, 0.17),
        bot: (0.50, 0.38, 0.78),
        glow: (0.66, 0.96, 0.92),
        accent: "#5fe3cf",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.686,
            stars: &PISCES_STARS,
            lines: &PISCES_LINES,
        },
    },
    // Taurus — fixed earth: malachite, one deep green from top to bottom with a lit vein at the
    // base. Chosen 2026-12-15 as variant T2 in docs/zodiac/design/phase-2.html.
    ZodiacTheme {
        id: "taurus",
        element: Element::Earth,
        top: (0.10, 0.46, 0.30),
        mid: (0.02, 0.10, 0.06),
        bot: (0.12, 0.34, 0.22),
        glow: (0.48, 0.90, 0.64),
        accent: "#3ddc84",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.610,
            stars: &TAURUS_STARS,
            lines: &TAURUS_LINES,
        },
    },
    // Gemini — mutable air: "citrine silver", cool silver above and a lime glint below; the
    // accent leans green so it never reads as Leo's amber. Chosen 2026-12-15 as variant G2.
    ZodiacTheme {
        id: "gemini",
        element: Element::Air,
        top: (0.72, 0.75, 0.80),
        mid: (0.10, 0.11, 0.13),
        bot: (0.46, 0.52, 0.32),
        glow: (0.94, 1.00, 0.66),
        accent: "#d4ec5c",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 1.026,
            stars: &GEMINI_STARS,
            lines: &GEMINI_LINES,
        },
    },
    // Cancer — cardinal water: "moonlit pearl", moon silver above a night-blue core. Chosen
    // 2026-12-15 as variant C1 in docs/zodiac/design/phase-3.html.
    ZodiacTheme {
        id: "cancer",
        element: Element::Water,
        top: (0.66, 0.72, 0.86),
        mid: (0.09, 0.11, 0.18),
        bot: (0.42, 0.48, 0.66),
        glow: (0.86, 0.90, 1.00),
        accent: "#a9c0ff",
        constellation: Constellation {
            min_core: 1.15,
            aspect: 0.529,
            stars: &CANCER_STARS,
            lines: &CANCER_LINES,
        },
    },
    // Virgo — mutable earth: "terracotta & olive", olive above, fired clay below. Chosen
    // 2026-12-15 as variant V3; Capricorn (graphite & bronze) must lean cooler to stay apart.
    ZodiacTheme {
        id: "virgo",
        element: Element::Earth,
        top: (0.44, 0.46, 0.26),
        mid: (0.09, 0.08, 0.05),
        bot: (0.62, 0.34, 0.22),
        glow: (0.96, 0.78, 0.56),
        accent: "#e39a6c",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.530,
            stars: &VIRGO_STARS,
            lines: &VIRGO_LINES,
        },
    },
    // Libra — cardinal air: rose quartz, top to bottom, over a soft plum core. Chosen 2026-12-15
    // as variant L1 in docs/zodiac/design/phase-4.html.
    ZodiacTheme {
        id: "libra",
        element: Element::Air,
        top: (0.82, 0.48, 0.62),
        mid: (0.20, 0.08, 0.14),
        bot: (0.64, 0.40, 0.52),
        glow: (1.00, 0.74, 0.84),
        accent: "#ff8fb8",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 1.360,
            stars: &LIBRA_STARS,
            lines: &LIBRA_LINES,
        },
    },
    // Scorpio — fixed water: "black garnet", wine leaning violet and nearly black at the core, so it
    // never reads as Aries' ember. Chosen 2026-12-15 as variant S2; Sagittarius must now lean
    // blue-violet, not magenta.
    ZodiacTheme {
        id: "scorpio",
        element: Element::Water,
        top: (0.40, 0.06, 0.30),
        mid: (0.06, 0.02, 0.06),
        bot: (0.26, 0.04, 0.24),
        glow: (0.92, 0.36, 0.70),
        accent: "#d6409f",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 1.047,
            stars: &SCORPIO_STARS,
            lines: &SCORPIO_LINES,
        },
    },
    // Sagittarius — mutable fire: "royal ember", royal violet over a smouldering rose-ash base.
    // Chosen 2026-12-16 as variant N1 in docs/zodiac/design/phase-5.html.
    ZodiacTheme {
        id: "sagittarius",
        element: Element::Fire,
        top: (0.42, 0.22, 0.74),
        mid: (0.09, 0.04, 0.18),
        bot: (0.62, 0.30, 0.40),
        glow: (0.80, 0.60, 1.00),
        accent: "#9d6bff",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.673,
            stars: &SAGITTARIUS_STARS,
            lines: &SAGITTARIUS_LINES,
        },
    },
    // Capricorn — cardinal earth: "slate & brass", cool slate above, yellow brass below, kept cooler
    // than Virgo's terracotta. Chosen 2026-12-16 as variant K2.
    ZodiacTheme {
        id: "capricorn",
        element: Element::Earth,
        top: (0.42, 0.46, 0.52),
        mid: (0.06, 0.07, 0.09),
        bot: (0.52, 0.46, 0.28),
        glow: (0.94, 0.86, 0.60),
        accent: "#cdb46a",
        constellation: Constellation {
            min_core: 0.9,
            aspect: 0.650,
            stars: &CAPRICORN_STARS,
            lines: &CAPRICORN_LINES,
        },
    },
];

pub fn theme(id: &str) -> Option<(usize, &'static ZodiacTheme)> {
    THEMES.iter().enumerate().find(|(_, t)| t.id == id)
}

/// Glow color after lightly blending in the album-art tint (if any).
pub fn blended_glow(t: &ZodiacTheme, art: Option<Rgb>) -> Rgb {
    match art {
        Some(a) => lerp(t.glow, a, ART_MIX),
        None => t.glow,
    }
}

pub fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (
        (a.0 + (b.0 - a.0) * t).clamp(0.0, 1.0),
        (a.1 + (b.1 - a.1) * t).clamp(0.0, 1.0),
        (a.2 + (b.2 - a.2) * t).clamp(0.0, 1.0),
    )
}

/// The glass material under the sign (`Config::glass_preset`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    Liquid,
    Frosted,
    Smoked,
    Crystal,
}

impl Material {
    pub fn from_preset(preset: &str) -> Self {
        match preset {
            "frosted" => Self::Frosted,
            "smoked" => Self::Smoked,
            "crystal" => Self::Crystal,
            _ => Self::Liquid,
        }
    }
}

/// The Glass Tint Opacity default, where the material recipes have the alphas chosen in
/// docs/zodiac/design/materials.html.
const DEFAULT_OPACITY: f32 = 0.46;

/// Alpha of Crystal's dark core. It never drops below 0.60, which keeps white text at 4.5:1 or
/// better over a light desktop; the slider only makes it denser.
pub fn crystal_core_alpha(opacity: f32, studio: bool) -> f32 {
    let studio_floor = if studio { 0.05 } else { 0.0 };
    (0.60 + (opacity - DEFAULT_OPACITY).max(0.0) * 0.25 + studio_floor).min(0.74)
}

/// A sign laid over a material: body gradient (top, core, bottom) with alphas, and rim alpha.
pub struct SignGlass {
    pub stops: [(Rgb, f32); 3],
    /// Alpha of the glow-colored rim.
    pub rim: f32,
}

/// Recipes LQ1 / CR1 / FR2 / SM3 (docs/zodiac/design.md). `art` is the album-art tint when
/// Ambient Glow is on; `live_blur` is true when the desktop behind the glass is blurred.
pub fn sign_glass(
    t: &ZodiacTheme,
    material: Material,
    art: Option<Rgb>,
    opacity: f32,
    live_blur: bool,
    studio: bool,
) -> SignGlass {
    let opacity = opacity.clamp(0.20, 0.92);
    let studio_floor = if studio { 0.05 } else { 0.0 };
    let w = blended_glow(t, art);
    let tinted = (lerp(t.top, w, 0.22), lerp(t.mid, w, 0.10), lerp(t.bot, w, 0.22));

    if material == Material::Liquid {
        // Higher floor than plain Liquid: over live blur the desktop otherwise desaturates the
        // sign color into a dusty neutral.
        let s = ((opacity - 0.20) / 0.68).clamp(0.0, 1.0);
        let mid_a = if live_blur {
            (0.62 + s * 0.26 + studio_floor).clamp(0.62, 0.90)
        } else {
            (0.70 + s * 0.22 + studio_floor).clamp(0.70, 0.94)
        };
        return SignGlass {
            stops: [
                (tinted.0, (mid_a * 0.92).clamp(0.50, 0.86)),
                (tinted.1, mid_a),
                (tinted.2, (mid_a * 0.96).clamp(0.55, 0.90)),
            ],
            rim: 0.36,
        };
    }

    // Without album art the other materials use the sign palette as is.
    let (top, mid, bot) = if art.is_some() { tinted } else { (t.top, t.mid, t.bot) };
    let shift = (opacity - DEFAULT_OPACITY) * 0.35 + studio_floor;
    let a = |base: f32| (base + shift).clamp(0.05, 0.96);
    let white = (1.0, 1.0, 1.0);
    let c = |r: u8, g: u8, b: u8| (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    match material {
        Material::Crystal => SignGlass {
            stops: [
                (lerp(white, top, 0.55), a(0.34)),
                (lerp(mid, (0.08, 0.12, 0.18), 0.30), crystal_core_alpha(opacity, studio)),
                (lerp(white, bot, 0.62), a(0.36)),
            ],
            rim: 0.58,
        },
        Material::Frosted => SignGlass {
            stops: [
                (lerp(c(48, 60, 80), top, 0.75), a(0.78)),
                (lerp(c(28, 36, 52), mid, 0.75), a(0.82)),
                (lerp(c(20, 26, 38), bot, 0.75), a(0.86)),
            ],
            rim: 0.30,
        },
        _ => SignGlass {
            stops: [
                (lerp(c(16, 18, 26), top, 0.25), a(0.90)),
                (lerp(c(9, 11, 17), mid, 0.25), a(0.93)),
                (lerp(c(5, 7, 11), bot, 0.25), a(0.95)),
            ],
            rim: 0.70,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast of white text on `color` at `alpha` over a light desktop.
    fn white_contrast_on_light(color: Rgb, alpha: f32) -> f32 {
        let lin = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let mix = |c: f32, bg: f32| lin(c * alpha + bg * (1.0 - alpha));
        let l = 0.2126 * mix(color.0, 0.86) + 0.7152 * mix(color.1, 0.89) + 0.0722 * mix(color.2, 0.94);
        1.05 / (l + 0.05)
    }

    #[test]
    fn crystal_core_keeps_white_text_readable_on_light_desktops() {
        for opacity in [0.20, 0.46, 0.92] {
            let a = crystal_core_alpha(opacity, false);
            let neutral = (24.0 / 255.0, 38.0 / 255.0, 60.0 / 255.0);
            assert!(white_contrast_on_light(neutral, a) >= 4.5);
            for t in &THEMES {
                let (mid, mid_a) = sign_glass(t, Material::Crystal, None, opacity, true, false).stops[1];
                assert!(white_contrast_on_light(mid, mid_a) >= 4.5, "{}", t.id);
            }
        }
    }

    #[test]
    fn recipes_match_the_mock_at_default_opacity() {
        let t = theme("leo").unwrap().1;
        let alphas = |m| sign_glass(t, m, None, DEFAULT_OPACITY, true, false).stops.map(|s| s.1);
        assert_eq!(alphas(Material::Frosted), [0.78, 0.82, 0.86]);
        assert_eq!(alphas(Material::Smoked), [0.90, 0.93, 0.95]);
        assert_eq!(alphas(Material::Crystal), [0.34, 0.60, 0.36]);
        assert_eq!(Material::from_preset("liquid"), Material::Liquid);
    }

    #[test]
    fn lookup_and_ids_are_unique() {
        assert!(theme("aries").is_some());
        assert!(theme("leo").is_some());
        assert!(theme("aquarius").is_some());
        assert!(theme("pisces").is_some());
        assert!(theme("taurus").is_some());
        assert!(theme("gemini").is_some());
        assert!(theme("cancer").is_some());
        assert!(theme("virgo").is_some());
        assert!(theme("libra").is_some());
        assert!(theme("scorpio").is_some());
        assert!(theme("sagittarius").is_some());
        assert!(theme("capricorn").is_some());
        assert!(theme("liquid").is_none());
        // All twelve signs are pickable now.
        assert!(SIGNS.iter().all(|s| s.theme().is_some()));
        for (i, a) in THEMES.iter().enumerate() {
            for b in &THEMES[i + 1..] {
                assert_ne!(a.id, b.id);
            }
            assert_eq!(a.accent.len(), 7);
        }
    }

    #[test]
    fn constellations_are_well_formed_and_fit() {
        for t in &THEMES {
            let c = &t.constellation;
            for &(x, y, _) in c.stars {
                assert!((0.0..=1.0).contains(&x) && (0.0..=c.aspect + 1e-3).contains(&y));
            }
            for &(a, b) in c.lines {
                assert!(a < c.stars.len() && b < c.stars.len() && a != b);
            }
            let pts = c.fit(100.0, 50.0, 80.0, 30.0);
            for &(x, y, core, halo) in &pts {
                assert!((60.0..=140.0).contains(&x) && (35.0..=65.0).contains(&y));
                assert!((0.9..=2.3).contains(&core) && halo >= core);
            }
        }
    }

    #[test]
    fn crowded_stars_keep_their_cores_apart() {
        // Taurus in a picker tile: the Hyades sit ~4 px apart around Aldebaran.
        let (_, t) = theme("taurus").unwrap();
        let pts = t.constellation.fit(60.0, 30.0, 81.0, 44.0);
        for (i, a) in pts.iter().enumerate() {
            for b in &pts[i + 1..] {
                let d = (a.0 - b.0).hypot(a.1 - b.1);
                if d > 2.6 {
                    assert!(a.2 + b.2 < d - 0.5, "cores touch at {d:.1} px");
                }
            }
        }
        // A spread-out figure keeps its magnitude sizes: Regulus stays the biggest dot.
        let (_, leo) = theme("leo").unwrap();
        let p = leo.constellation.fit(60.0, 30.0, 81.0, 44.0);
        assert!((p[0].2 - (2.8f32 - 1.35 * 0.45)).abs() < 1e-4);
    }

    #[test]
    fn faint_cancer_keeps_a_larger_minimum_dot() {
        let (_, t) = theme("cancer").unwrap();
        // Island emblem size: every star, Praesepe included, stays at or above the raised floor.
        for &(_, _, core, _) in &t.constellation.fit(100.0, 50.0, 74.0, 30.0) {
            assert!(core >= 1.15 - 1e-4);
        }
    }

    #[test]
    fn signs_are_complete_and_in_calendar_order() {
        assert_eq!(SIGNS[0].id, "aquarius");
        for (i, a) in SIGNS.iter().enumerate() {
            for b in &SIGNS[i + 1..] {
                assert_ne!(a.id, b.id);
            }
            if i > 0 {
                assert!(a.start > SIGNS[i - 1].start, "{} out of calendar order", a.id);
            }
            assert!(!a.glyph.is_empty());
        }
        // Every pickable theme must be one of the 12 signs.
        for t in &THEMES {
            assert!(sign(t.id).is_some(), "theme {} has no sign", t.id);
        }
    }

    #[test]
    fn glyphs_stay_in_their_box() {
        for s in &SIGNS {
            assert!(matches!(s.glyph[0], G::M(..) | G::O(..)), "{} must start with a move", s.id);
            for op in glyph_ops(s.glyph) {
                let pts: &[f32] = &match op {
                    PathOp::Move(x, y) | PathOp::Line(x, y) => vec![x, y],
                    PathOp::Cubic(a, b, c, d, e, f) => vec![a, b, c, d, e, f],
                    PathOp::Close => vec![],
                };
                for &v in pts {
                    assert!((0.5..=23.5).contains(&v), "{} glyph point {v} outside box", s.id);
                }
            }
        }
    }

    #[test]
    fn art_mix_keeps_sign_dominant() {
        let (_, t) = theme("aries").unwrap();
        let g = blended_glow(t, Some((0.0, 0.0, 1.0)));
        assert!(g.0 > g.2, "red must still dominate a blue album tint");
    }
}
