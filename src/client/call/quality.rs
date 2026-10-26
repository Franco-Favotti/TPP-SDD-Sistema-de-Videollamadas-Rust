use std::time::Duration;

// Fase roja del Hito 1: tipos y firmas con cuerpos provisorios que devuelven valores por
// defecto. Las constantes quedan en 0 hasta la task 2.5.

/// Pérdida en %: [umbral de "Buena" (menor estricto), umbral de "Mala" (mayor o igual)].
pub const QUALITY_LOSS_PCT: [f64; 2] = [0.0, 0.0];
/// Jitter en ms: [buena, mala].
pub const QUALITY_JITTER_MS: [f64; 2] = [0.0, 0.0];
/// RTT en ms: [buena, mala].
pub const QUALITY_RTT_MS: [f64; 2] = [0.0, 0.0];
/// Muestras seguidas del mismo nivel mejor necesarias para subir de nivel.
pub const QUALITY_HYSTERESIS_REPORTS: u32 = 0;
/// Segundos sin reportes tras los cuales el nivel pasa a "Sin datos".
pub const QUALITY_STALE_SECS: u64 = 0;

/// Motivo por el que una muestra de calidad se descarta (R5).
#[derive(Debug, Clone, PartialEq)]
pub enum QualityError {
    RttNegativo(f64),
    RttFueraDeRango(f64),
    JitterFueraDeRango(f64),
    PerdidaFueraDeRango(f64),
    ClockRateInvalido,
}

/// Nivel del indicador, ordenado de mejor a peor; `SinDatos` es neutro al combinar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum QualityLevel {
    #[default]
    SinDatos,
    Buena,
    Regular,
    Mala,
}

impl QualityLevel {
    /// Peor de los dos niveles (R1).
    pub fn peor(self, _otro: Self) -> Self {
        QualityLevel::default()
    }
}

/// Umbrales, histéresis y tiempo sin datos del clasificador.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QualityThresholds {
    pub loss_pct: [f64; 2],
    pub jitter_ms: [f64; 2],
    pub rtt_ms: [f64; 2],
    pub hysteresis_reports: u32,
    pub stale_after: Duration,
}

/// Muestra de calidad de un sentido, validada al construirse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualitySample {
    loss_pct: f64,
    jitter_ms: f64,
    rtt_ms: Option<f64>,
}

impl QualitySample {
    pub fn new(loss_pct: f64, jitter_ms: f64, rtt_ms: Option<f64>) -> Result<Self, QualityError> {
        Ok(Self {
            loss_pct,
            jitter_ms,
            rtt_ms,
        })
    }

    pub fn loss_pct(&self) -> f64 {
        self.loss_pct
    }

    pub fn jitter_ms(&self) -> f64 {
        self.jitter_ms
    }

    pub fn rtt_ms(&self) -> Option<f64> {
        self.rtt_ms
    }
}

/// `fraction_lost` (0..255) a porcentaje (R3).
pub fn loss_percent(_fraction_lost: u8) -> f64 {
    0.0
}

/// Jitter en ticks del reloj RTP a ms (R14).
pub fn jitter_ms(_ticks: u32, _clock_rate: u32) -> Result<f64, QualityError> {
    Ok(0.0)
}

/// RTT en ms desde llegada, LSR y DLSR en NTP compacto; `None` si LSR es 0 (R4).
pub fn compact_rtt_ms(_arrival: u32, _lsr: u32, _dlsr: u32) -> Option<f64> {
    None
}

/// Nivel de una muestra según la peor métrica (R1, R2).
pub fn classify(_sample: &QualitySample, _thresholds: &QualityThresholds) -> QualityLevel {
    QualityLevel::default()
}

/// Nivel de un sentido en el tiempo, con histéresis y "Sin datos" (R6, R7).
#[derive(Debug, Clone)]
pub struct QualityTracker {
    thresholds: QualityThresholds,
    level: QualityLevel,
}

impl QualityTracker {
    pub fn new(thresholds: QualityThresholds) -> Self {
        Self {
            thresholds,
            level: QualityLevel::default(),
        }
    }

    pub fn on_sample(&mut self, _sample: &QualitySample, _now: Duration) -> QualityLevel {
        self.level
    }

    pub fn level(&self, _now: Duration) -> QualityLevel {
        self.level
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.thresholds.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Umbrales del Background del Hito 1, independientes de las constantes de producción.
    fn umbrales_test() -> QualityThresholds {
        QualityThresholds {
            loss_pct: [2.0, 10.0],
            jitter_ms: [30.0, 100.0],
            rtt_ms: [150.0, 400.0],
            hysteresis_reports: 3,
            stale_after: Duration::from_secs(5),
        }
    }

    fn muestra(loss_pct: f64, jitter_ms: f64, rtt_ms: Option<f64>) -> QualitySample {
        QualitySample::new(loss_pct, jitter_ms, rtt_ms).expect("muestra de test válida")
    }

    fn buena() -> QualitySample {
        muestra(1.0, 20.0, Some(100.0))
    }

    fn regular() -> QualitySample {
        muestra(5.0, 20.0, Some(100.0))
    }

    fn mala() -> QualitySample {
        muestra(20.0, 20.0, Some(100.0))
    }

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    fn aprox(actual: f64, esperado: f64, tolerancia: f64) -> bool {
        (actual - esperado).abs() < tolerancia
    }

    #[test]
    fn calidad_1_1_convierte_fraction_lost_a_porcentaje() {
        assert!(aprox(loss_percent(0), 0.0, 0.01), "{}", loss_percent(0));
        assert!(aprox(loss_percent(26), 10.16, 0.01), "{}", loss_percent(26));
        assert!(
            aprox(loss_percent(255), 99.61, 0.01),
            "{}",
            loss_percent(255)
        );
    }

    #[test]
    fn calidad_1_2_convierte_jitter_a_ms_segun_reloj() {
        let video = jitter_ms(4050, 90_000).expect("reloj de video válido");
        let audio = jitter_ms(2160, 48_000).expect("reloj de audio válido");
        assert!(aprox(video, 45.0, 1e-6), "video: {video}");
        assert!(aprox(audio, 45.0, 1e-6), "audio: {audio}");
    }

    #[test]
    fn calidad_1_3_clasifica_muestra_buena() {
        let s = muestra(1.0, 20.0, Some(100.0));
        assert_eq!(classify(&s, &umbrales_test()), QualityLevel::Buena);
    }

    #[test]
    fn calidad_1_4_calcula_rtt_desde_lsr_y_dlsr() {
        let rtt = compact_rtt_ms(0x0001_C000, 0x0001_0000, 0x0000_8000);
        assert!(matches!(rtt, Some(ms) if aprox(ms, 250.0, 1e-6)), "{rtt:?}");
    }

    #[test]
    fn calidad_1_5_lsr_cero_sin_rtt_no_baja_nivel() {
        assert_eq!(compact_rtt_ms(0x0001_C000, 0, 0x0000_8000), None);
        let s = muestra(1.0, 20.0, None);
        assert_eq!(classify(&s, &umbrales_test()), QualityLevel::Buena);
    }

    #[test]
    fn calidad_1_6_limites_exactos_mala_y_regular() {
        let t = umbrales_test();
        let malas = [
            muestra(10.0, 20.0, Some(100.0)),
            muestra(1.0, 100.0, Some(100.0)),
            muestra(1.0, 20.0, Some(400.0)),
        ];
        for s in &malas {
            assert_eq!(classify(s, &t), QualityLevel::Mala, "{s:?}");
        }
        let regulares = [
            muestra(9.9, 20.0, Some(100.0)),
            muestra(1.0, 99.0, Some(100.0)),
            muestra(1.0, 20.0, Some(399.0)),
        ];
        for s in &regulares {
            assert_eq!(classify(s, &t), QualityLevel::Regular, "{s:?}");
        }
    }

    #[test]
    fn calidad_1_7_combina_sentidos_con_el_peor() {
        assert_eq!(
            QualityLevel::Buena.peor(QualityLevel::Mala),
            QualityLevel::Mala
        );
        assert_eq!(
            QualityLevel::SinDatos.peor(QualityLevel::Regular),
            QualityLevel::Regular
        );
        assert_eq!(
            QualityLevel::Regular.peor(QualityLevel::SinDatos),
            QualityLevel::Regular
        );
    }

    #[test]
    fn calidad_1_8_rechaza_muestras_invalidas() {
        assert!(matches!(
            QualitySample::new(1.0, 20.0, Some(-1.0)),
            Err(QualityError::RttNegativo(_))
        ));
        assert!(matches!(
            QualitySample::new(1.0, 20.0, Some(61_000.0)),
            Err(QualityError::RttFueraDeRango(_))
        ));
        assert!(matches!(
            QualitySample::new(1.0, 11_000.0, Some(100.0)),
            Err(QualityError::JitterFueraDeRango(_))
        ));
        // Casos adicionales: pérdida fuera de rango y reloj inválido.
        assert!(matches!(
            QualitySample::new(101.0, 20.0, Some(100.0)),
            Err(QualityError::PerdidaFueraDeRango(_))
        ));
        assert!(matches!(
            QualitySample::new(f64::NAN, 20.0, Some(100.0)),
            Err(QualityError::PerdidaFueraDeRango(_))
        ));
        assert_eq!(jitter_ms(4050, 0), Err(QualityError::ClockRateInvalido));
    }

    #[test]
    fn calidad_1_9_baja_inmediata_y_primera_muestra() {
        let mut tracker = QualityTracker::new(umbrales_test());
        tracker.on_sample(&buena(), secs(0));
        assert_eq!(tracker.level(secs(0)), QualityLevel::Buena);
        tracker.on_sample(&mala(), secs(1));
        assert_eq!(tracker.level(secs(1)), QualityLevel::Mala);

        // Desde "Sin datos", la primera muestra fija su nivel, sea cual sea.
        for (s, esperado) in [
            (buena(), QualityLevel::Buena),
            (regular(), QualityLevel::Regular),
            (mala(), QualityLevel::Mala),
        ] {
            let mut tracker = QualityTracker::new(umbrales_test());
            assert_eq!(tracker.on_sample(&s, secs(0)), esperado);
        }

        // Pasado el tiempo sin datos, la muestra nueva fija el nivel sin histéresis.
        let mut tracker = QualityTracker::new(umbrales_test());
        tracker.on_sample(&mala(), secs(0));
        assert_eq!(tracker.on_sample(&buena(), secs(5)), QualityLevel::Buena);
    }

    #[test]
    fn calidad_1_10_sube_tras_tres_muestras_seguidas() {
        let mut tracker = QualityTracker::new(umbrales_test());
        tracker.on_sample(&mala(), secs(0));
        tracker.on_sample(&buena(), secs(1));
        tracker.on_sample(&buena(), secs(2));
        assert_eq!(tracker.level(secs(2)), QualityLevel::Mala);
        tracker.on_sample(&buena(), secs(3));
        assert_eq!(tracker.level(secs(3)), QualityLevel::Buena);

        // Una "Regular" en medio reinicia la racha de "Buena" y arranca la suya.
        let mut tracker = QualityTracker::new(umbrales_test());
        tracker.on_sample(&mala(), secs(0));
        tracker.on_sample(&buena(), secs(1));
        tracker.on_sample(&buena(), secs(2));
        tracker.on_sample(&regular(), secs(3));
        assert_eq!(tracker.level(secs(3)), QualityLevel::Mala);
        tracker.on_sample(&regular(), secs(4));
        tracker.on_sample(&regular(), secs(5));
        assert_eq!(tracker.level(secs(5)), QualityLevel::Regular);
    }

    #[test]
    fn calidad_1_11_sin_datos_a_los_cinco_segundos() {
        let mut tracker = QualityTracker::new(umbrales_test());
        assert_eq!(tracker.level(secs(0)), QualityLevel::SinDatos);
        tracker.on_sample(&buena(), secs(0));
        assert_eq!(
            tracker.level(Duration::from_millis(4_900)),
            QualityLevel::Buena
        );
        assert_eq!(tracker.level(secs(5)), QualityLevel::SinDatos);
    }

    #[test]
    fn calidad_1_12_constantes_de_produccion() {
        assert_eq!(QUALITY_LOSS_PCT, [2.0, 10.0]);
        assert_eq!(QUALITY_JITTER_MS, [30.0, 100.0]);
        assert_eq!(QUALITY_RTT_MS, [150.0, 400.0]);
        assert_eq!(QUALITY_HYSTERESIS_REPORTS, 3);
        assert_eq!(QUALITY_STALE_SECS, 5);
        assert_eq!(QualityThresholds::default(), umbrales_test());
    }
}
