//! Utilidades numéricas: logística, gerador aleatório determinístico e normal padrão.

/// Milissegundos em um dia.
pub const DIA_MS: f64 = 86_400_000.0;

/// Curva logística σ(x) = 1 / (1 + e^(−x)).
#[inline]
pub fn sig(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// Inversa da logística.
#[inline]
pub fn logit(p: f64) -> f64 {
    (p / (1.0 - p)).ln()
}

#[inline]
pub fn clamp(x: f64, a: f64, b: f64) -> f64 {
    x.max(a).min(b)
}

/// Função de distribuição da normal padrão Φ(x) (erro < 1,5e-7; Abramowitz & Stegun 7.1.26).
pub fn fi(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let p = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let erf = 1.0 - p * (-z * z).exp();
    if x >= 0.0 {
        0.5 * (1.0 + erf)
    } else {
        0.5 * (1.0 - erf)
    }
}

/// Gerador xoshiro256** com semente (reprodutível: a mesma semente dá a mesma previsão)
/// e normal padrão por Box–Muller.
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
    guardado: Option<f64>,
}

impl Rng {
    pub fn new(semente: u64) -> Self {
        // SplitMix64 para espalhar a semente nos 4 estados.
        let mut z = semente.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut s = [0u64; 4];
        for x in s.iter_mut() {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut v = z;
            v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *x = v ^ (v >> 31);
        }
        Rng { s, guardado: None }
    }

    #[inline]
    fn proximo(&mut self) -> u64 {
        let r = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        r
    }

    /// Uniforme em [0, 1).
    #[inline]
    pub fn u(&mut self) -> f64 {
        (self.proximo() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Normal padrão N(0, 1).
    pub fn n(&mut self) -> f64 {
        if let Some(g) = self.guardado.take() {
            return g;
        }
        let mut a = 0.0;
        while a <= 1e-12 {
            a = self.u();
        }
        let b = self.u();
        let r = (-2.0 * a.ln()).sqrt();
        let ang = 2.0 * std::f64::consts::PI * b;
        self.guardado = Some(r * ang.sin());
        r * ang.cos()
    }

    /// Gama(k, 1) por Marsaglia & Tsang (2000); k < 1 pelo truque Gama(k+1)·U^(1/k).
    /// Número de sorteios variável (rejeição): use num fluxo próprio quando a conta depende
    /// de números aleatórios comuns.
    pub fn gama(&mut self, k: f64) -> f64 {
        if !(k > 0.0) {
            return 0.0;
        }
        if k < 1.0 {
            let mut u = self.u();
            while u <= 1e-300 {
                u = self.u();
            }
            return self.gama(k + 1.0) * u.powf(1.0 / k);
        }
        let d = k - 1.0 / 3.0;
        let c = 1.0 / (9.0 * d).sqrt();
        loop {
            let (mut x, mut v);
            loop {
                x = self.n();
                v = 1.0 + c * x;
                if v > 0.0 {
                    break;
                }
            }
            v = v * v * v;
            let u = self.u();
            if u < 1.0 - 0.0331 * x * x * x * x || u.ln() < 0.5 * x * x + d * (1.0 - v + v.ln()) {
                return d * v;
            }
        }
    }

    /// Sorteio de uma Dirichlet(α) em `saida` (soma 1).
    pub fn dirichlet(&mut self, alfa: &[f64], saida: &mut Vec<f64>) {
        saida.clear();
        saida.extend(alfa.iter().map(|&a| self.gama(a)));
        let s: f64 = saida.iter().sum();
        if s > 0.0 {
            saida.iter_mut().for_each(|x| *x /= s);
        } else {
            let n = alfa.len().max(1) as f64;
            saida.iter_mut().for_each(|x| *x = 1.0 / n);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn normal_tem_media_zero_e_variancia_um() {
        let mut r = Rng::new(42);
        let n = 200_000;
        let (mut s, mut s2) = (0.0, 0.0);
        for _ in 0..n {
            let x = r.n();
            s += x;
            s2 += x * x;
        }
        let m = s / n as f64;
        let v = s2 / n as f64 - m * m;
        assert!(m.abs() < 0.01, "média {m}");
        assert!((v - 1.0).abs() < 0.02, "variância {v}");
    }

    #[test]
    fn gama_e_dirichlet_tem_a_media_e_a_variancia_certas() {
        let mut r = Rng::new(3);
        for k in [0.3, 1.0, 4.5] {
            let n = 100_000;
            let (mut s, mut s2) = (0.0, 0.0);
            for _ in 0..n {
                let x = r.gama(k);
                s += x;
                s2 += x * x;
            }
            let m = s / n as f64;
            let v = s2 / n as f64 - m * m;
            assert!((m - k).abs() < 0.03 * k.max(1.0), "k {k}: média {m}");
            assert!((v - k).abs() < 0.06 * k.max(1.0), "k {k}: variância {v}");
        }
        // Dirichlet(κ·p): média p, variância p(1−p)/(κ+1)
        let p = [0.5, 0.3, 0.2];
        let kappa = 20.0;
        let alfa: Vec<f64> = p.iter().map(|x| x * kappa).collect();
        let mut out = Vec::new();
        let (mut s, mut s2) = (0.0, 0.0);
        let n = 50_000;
        for _ in 0..n {
            r.dirichlet(&alfa, &mut out);
            assert!((out.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            s += out[1];
            s2 += out[1] * out[1];
        }
        let m = s / n as f64;
        let v = s2 / n as f64 - m * m;
        assert!((m - 0.3).abs() < 0.005, "média {m}");
        assert!((v - 0.3 * 0.7 / 21.0).abs() < 0.0015, "variância {v}");
    }

    #[test]
    fn semente_reprodutivel() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..100 {
            assert_eq!(a.u(), b.u());
        }
    }
}
