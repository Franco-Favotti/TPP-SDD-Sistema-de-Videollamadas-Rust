use crate::config_loader::{Config, ConfigValue};
use std::fmt::Display;
use std::time::Duration;

/// Pérdida en %: [umbral de "Buena" (menor estricto), umbral de "Mala" (mayor o igual)].
pub const QUALITY_LOSS_PCT: [f64; 2] = [2.0, 10.0];
/// Jitter en ms: [buena, mala].
pub const QUALITY_JITTER_MS: [f64; 2] = [30.0, 100.0];
/// RTT en ms: [buena, mala].
pub const QUALITY_RTT_MS: [f64; 2] = [150.0, 400.0];
/// Muestras seguidas del mismo nivel mejor necesarias para subir de nivel.
pub const QUALITY_HYSTERESIS_REPORTS: u32 = 3;
/// Segundos sin reportes tras los cuales el nivel pasa a "Sin datos".
pub const QUALITY_STALE_SECS: u64 = 5;

/// Motivo por el que una muestra de calidad se descarta (R5).
#[derive(Debug, Clone, PartialEq)]
pub enum QualityError {
    RttNegativo(f64),
    RttFueraDeRango(f64),
    JitterFueraDeRango(f64),
    PerdidaFueraDeRango(f64),
    ClockRateInvalido,
    /// Umbral de configuración inválido; lleva la clave de `client.config`.
    UmbralInvalido(&'static str),
}

impl Display for QualityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QualityError::RttNegativo(ms) => write!(f, "RTT negativo: {} ms", ms),
            QualityError::RttFueraDeRango(ms) => write!(f, "RTT fuera de rango: {} ms", ms),
            QualityError::JitterFueraDeRango(ms) => {
                write!(f, "Jitter fuera de rango: {} ms", ms)
            }
            QualityError::PerdidaFueraDeRango(pct) => {
                write!(f, "Perdida fuera de rango: {} %", pct)
            }
            QualityError::ClockRateInvalido => write!(f, "Clock rate invalido: 0"),
            QualityError::UmbralInvalido(clave) => write!(f, "Umbral invalido: {}", clave),
        }
    }
}

impl std::error::Error for QualityError {}

/// RTT máximo aceptado de una muestra, en ms (R5).
const MAX_RTT_MS: f64 = 60_000.0;
/// El mismo RTT máximo en NTP compacto (1/65536 s).
const MAX_RTT_COMPACT: u32 = 60 * 65_536;
/// Magnitud por debajo de la cual un RTT negativo es redondeo de DLSR y se toma como 0, en ms.
const RTT_NEGATIVE_TOLERANCE_MS: f64 = 1.0;
/// Jitter máximo aceptado de una muestra, en ms (R5).
const MAX_JITTER_MS: f64 = 10_000.0;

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
    pub fn peor(self, otro: Self) -> Self {
        self.max(otro)
    }
}

/// Umbrales, histéresis y tiempo sin datos del clasificador.
/// Cada par de umbrales es [buena, mala]. `Default` usa los valores de producción.
#[derive(Debug, Clone, PartialEq)]
pub struct QualityThresholds {
    pub loss_pct: [f64; 2],
    pub jitter_ms: [f64; 2],
    pub rtt_ms: [f64; 2],
    pub hysteresis_reports: u32,
    pub stale_after: Duration,
}

impl Default for QualityThresholds {
    fn default() -> Self {
        Self {
            loss_pct: QUALITY_LOSS_PCT,
            jitter_ms: QUALITY_JITTER_MS,
            rtt_ms: QUALITY_RTT_MS,
            hysteresis_reports: QUALITY_HYSTERESIS_REPORTS,
            stale_after: Duration::from_secs(QUALITY_STALE_SECS),
        }
    }
}

/// Claves de `client.config` de cada par [buena, mala].
const LOSS_KEYS: [&str; 2] = ["quality_loss_good_pct", "quality_loss_bad_pct"];
const JITTER_KEYS: [&str; 2] = ["quality_jitter_good_ms", "quality_jitter_bad_ms"];
const RTT_KEYS: [&str; 2] = ["quality_rtt_good_ms", "quality_rtt_bad_ms"];
const HYSTERESIS_KEY: &str = "quality_hysteresis_reports";
const STALE_KEY: &str = "quality_stale_secs";

impl QualityThresholds {
    /// Rechaza umbrales no finitos o negativos, buena > mala, histéresis 0 y tiempo sin datos 0.
    /// El error nombra la clave de `client.config` del valor rechazado.
    pub fn validate(&self) -> Result<(), QualityError> {
        for ([buena, mala], [clave_buena, clave_mala]) in [
            (self.loss_pct, LOSS_KEYS),
            (self.jitter_ms, JITTER_KEYS),
            (self.rtt_ms, RTT_KEYS),
        ] {
            if !(buena.is_finite() && buena >= 0.0) {
                return Err(QualityError::UmbralInvalido(clave_buena));
            }
            if !(mala.is_finite() && mala >= 0.0) {
                return Err(QualityError::UmbralInvalido(clave_mala));
            }
            if buena > mala {
                return Err(QualityError::UmbralInvalido(clave_buena));
            }
        }
        if self.hysteresis_reports == 0 {
            return Err(QualityError::UmbralInvalido(HYSTERESIS_KEY));
        }
        if self.stale_after.is_zero() {
            return Err(QualityError::UmbralInvalido(STALE_KEY));
        }
        Ok(())
    }

    /// Lee los umbrales de las claves `quality_*`; una clave ausente toma el valor de producción.
    /// Una clave que no es un entero, o un entero fuera de rango, se rechaza.
    pub fn from_config(config: &Config) -> Result<Self, QualityError> {
        let par = |[clave_buena, clave_mala]: [&'static str; 2], [buena, mala]: [f64; 2]| {
            Ok::<_, QualityError>([
                read_number(config, clave_buena, buena, |n| Some(f64::from(n)))?,
                read_number(config, clave_mala, mala, |n| Some(f64::from(n)))?,
            ])
        };
        let thresholds = Self {
            loss_pct: par(LOSS_KEYS, QUALITY_LOSS_PCT)?,
            jitter_ms: par(JITTER_KEYS, QUALITY_JITTER_MS)?,
            rtt_ms: par(RTT_KEYS, QUALITY_RTT_MS)?,
            hysteresis_reports: read_number(
                config,
                HYSTERESIS_KEY,
                QUALITY_HYSTERESIS_REPORTS,
                |n| u32::try_from(n).ok(),
            )?,
            stale_after: Duration::from_secs(read_number(
                config,
                STALE_KEY,
                QUALITY_STALE_SECS,
                |n| u64::try_from(n).ok(),
            )?),
        };
        thresholds.validate()?;
        Ok(thresholds)
    }

    /// Como `from_config`, pero ante un error devuelve los valores de producción y el error.
    pub fn from_config_or_default(config: &Config) -> (Self, Option<QualityError>) {
        match Self::from_config(config) {
            Ok(thresholds) => (thresholds, None),
            Err(e) => (Self::default(), Some(e)),
        }
    }
}

/// Lee un entero de la config: `default` si la clave falta, `Err` si no es un entero o si
/// `convert` lo rechaza.
fn read_number<T>(
    config: &Config,
    key: &'static str,
    default: T,
    convert: impl Fn(i32) -> Option<T>,
) -> Result<T, QualityError> {
    match config.get_value(key) {
        None => Ok(default),
        Some(ConfigValue::Number(n)) => convert(*n).ok_or(QualityError::UmbralInvalido(key)),
        Some(_) => Err(QualityError::UmbralInvalido(key)),
    }
}

/// Muestra de calidad de un sentido, validada al construirse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualitySample {
    loss_pct: f64,
    jitter_ms: f64,
    rtt_ms: Option<f64>,
}

impl QualitySample {
    /// Valida los rangos de R5: pérdida en 0..=100 %, jitter en 0..=10 s y RTT en 0..=60 s.
    /// Los valores no numéricos (NaN) se rechazan.
    pub fn new(loss_pct: f64, jitter_ms: f64, rtt_ms: Option<f64>) -> Result<Self, QualityError> {
        if !(0.0..=100.0).contains(&loss_pct) {
            return Err(QualityError::PerdidaFueraDeRango(loss_pct));
        }
        if !(0.0..=MAX_JITTER_MS).contains(&jitter_ms) {
            return Err(QualityError::JitterFueraDeRango(jitter_ms));
        }
        if let Some(rtt) = rtt_ms {
            if rtt < 0.0 {
                return Err(QualityError::RttNegativo(rtt));
            }
            if rtt.is_nan() || rtt > MAX_RTT_MS {
                return Err(QualityError::RttFueraDeRango(rtt));
            }
        }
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
pub fn loss_percent(fraction_lost: u8) -> f64 {
    f64::from(fraction_lost) * 100.0 / 256.0
}

/// Jitter en ticks del reloj RTP a ms (R14).
pub fn jitter_ms(ticks: u32, clock_rate: u32) -> Result<f64, QualityError> {
    if clock_rate == 0 {
        return Err(QualityError::ClockRateInvalido);
    }
    Ok(f64::from(ticks) * 1000.0 / f64::from(clock_rate))
}

/// RTT en ms desde llegada, LSR y DLSR en NTP compacto; `None` si LSR es 0 (R4).
///
/// La resta tolera la vuelta del contador de 32 bits. Con 32 bits no se distingue un negativo
/// de un enorme: la diferencia es negativa solo si su magnitud no supera 60 s; si no, se toma
/// como positiva y la `QualitySample` la rechaza como fuera de rango. Un negativo de menos de
/// 1 ms es redondeo de DLSR y vale 0; uno mayor se rechaza al construir la `QualitySample`.
pub fn compact_rtt_ms(arrival: u32, lsr: u32, dlsr: u32) -> Option<f64> {
    if lsr == 0 {
        return None;
    }
    let diferencia = arrival.wrapping_sub(lsr).wrapping_sub(dlsr);
    let atras = diferencia.wrapping_neg();
    let compacto = if diferencia > MAX_RTT_COMPACT && atras <= MAX_RTT_COMPACT {
        -f64::from(atras)
    } else {
        f64::from(diferencia)
    };
    let rtt = compacto * 1000.0 / 65_536.0;
    if rtt < 0.0 && rtt > -RTT_NEGATIVE_TOLERANCE_MS {
        return Some(0.0);
    }
    Some(rtt)
}

/// Nivel de una muestra según la peor métrica (R1, R2).
///
/// Un RTT sin dato no participa. Nunca devuelve `SinDatos`.
pub fn classify(sample: &QualitySample, thresholds: &QualityThresholds) -> QualityLevel {
    let mut level = classify_metric(sample.loss_pct, thresholds.loss_pct)
        .peor(classify_metric(sample.jitter_ms, thresholds.jitter_ms));
    if let Some(rtt) = sample.rtt_ms {
        level = level.peor(classify_metric(rtt, thresholds.rtt_ms));
    }
    level
}

/// Nivel de una métrica: "Mala" si es mayor o igual a `mala`, "Buena" si es menor estricto que
/// `buena` y "Regular" en otro caso (R2).
fn classify_metric(value: f64, [buena, mala]: [f64; 2]) -> QualityLevel {
    if value >= mala {
        QualityLevel::Mala
    } else if value < buena {
        QualityLevel::Buena
    } else {
        QualityLevel::Regular
    }
}

/// Nivel de un sentido en el tiempo, con histéresis y "Sin datos" (R6, R7).
///
/// El reloj es un `Duration` desde un origen arbitrario (por ejemplo, el inicio de la llamada).
#[derive(Debug, Clone)]
pub struct QualityTracker {
    thresholds: QualityThresholds,
    level: QualityLevel,
    // Nivel mejor que el actual y cantidad de muestras seguidas en ese nivel.
    racha: Option<(QualityLevel, u32)>,
    last_report: Option<Duration>,
}

impl QualityTracker {
    pub fn new(thresholds: QualityThresholds) -> Self {
        Self {
            thresholds,
            level: QualityLevel::default(),
            racha: None,
            last_report: None,
        }
    }

    /// Registra una muestra en `now` y devuelve el nivel resultante.
    ///
    /// Desde "Sin datos" (sin muestras previas o con `stale_after` vencido), la muestra fija el
    /// nivel directo. Una muestra igual o peor que el nivel actual lo fija de inmediato y
    /// reinicia la racha. Una mejor suma a la racha de su nivel (o arranca una nueva) y el nivel
    /// sube cuando la racha llega a `hysteresis_reports`.
    pub fn on_sample(&mut self, sample: &QualitySample, now: Duration) -> QualityLevel {
        let nuevo = classify(sample, &self.thresholds);
        if self.level(now) == QualityLevel::SinDatos || nuevo >= self.level {
            self.level = nuevo;
            self.racha = None;
        } else {
            let seguidas = match self.racha {
                Some((nivel, n)) if nivel == nuevo => n + 1,
                _ => 1,
            };
            if seguidas >= self.thresholds.hysteresis_reports {
                self.level = nuevo;
                self.racha = None;
            } else {
                self.racha = Some((nuevo, seguidas));
            }
        }
        // Un evento rezagado (reloj anterior al último reporte) no achica la ventana sin datos.
        self.last_report = Some(self.last_report.map_or(now, |last| last.max(now)));
        self.level
    }

    /// Nivel en `now`: "Sin datos" si nunca hubo muestras o si pasó al menos `stale_after`
    /// desde la última.
    pub fn level(&self, now: Duration) -> QualityLevel {
        match self.last_report {
            Some(last) if now.saturating_sub(last) < self.thresholds.stale_after => self.level,
            _ => QualityLevel::SinDatos,
        }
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

        // Un negativo de menos de 1 ms es redondeo de DLSR y se toma como 0.
        let (lsr, dlsr) = (0x0001_0000, 0x0000_8000);
        let rtt = compact_rtt_ms(lsr + dlsr - 32, lsr, dlsr);
        assert_eq!(rtt, Some(0.0));
        // Desde 1 ms, sigue siendo negativo.
        let rtt = compact_rtt_ms(lsr + dlsr - 66, lsr, dlsr);
        assert!(matches!(rtt, Some(ms) if ms < -1.0), "{rtt:?}");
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
        let rechazo = |loss, jitter, rtt| {
            QualitySample::new(loss, jitter, rtt).expect_err("la muestra debía rechazarse")
        };

        let err = rechazo(1.0, 20.0, Some(-1.0));
        assert!(matches!(err, QualityError::RttNegativo(_)));
        assert_eq!(err.to_string(), "RTT negativo: -1 ms");

        let err = rechazo(1.0, 20.0, Some(61_000.0));
        assert!(matches!(err, QualityError::RttFueraDeRango(_)));
        assert_eq!(err.to_string(), "RTT fuera de rango: 61000 ms");

        // Una diferencia de más de 60 s es un RTT enorme, aunque leída con signo sea negativa.
        let lsr: u32 = 0x0001_0000;
        for diferencia in [0x8000_0000_u32, 0xFF00_0000] {
            let rtt = compact_rtt_ms(lsr.wrapping_add(diferencia), lsr, 0);
            let err = rechazo(1.0, 20.0, rtt);
            assert!(matches!(err, QualityError::RttFueraDeRango(_)), "{err:?}");
        }

        let err = rechazo(1.0, 11_000.0, Some(100.0));
        assert!(matches!(err, QualityError::JitterFueraDeRango(_)));
        assert_eq!(err.to_string(), "Jitter fuera de rango: 11000 ms");

        // Casos adicionales: pérdida fuera de rango y reloj inválido.
        let err = rechazo(101.0, 20.0, Some(100.0));
        assert!(matches!(err, QualityError::PerdidaFueraDeRango(_)));
        assert_eq!(err.to_string(), "Perdida fuera de rango: 101 %");

        let err = rechazo(f64::NAN, 20.0, Some(100.0));
        assert!(matches!(err, QualityError::PerdidaFueraDeRango(_)));

        let err = jitter_ms(4050, 0).expect_err("clock_rate 0 debía rechazarse");
        assert_eq!(err, QualityError::ClockRateInvalido);
        assert_eq!(err.to_string(), "Clock rate invalido: 0");

        // Los valores en el límite se aceptan y la muestra los conserva.
        let s = QualitySample::new(1.0, 20.0, Some(60_000.0)).expect("RTT de 60 s aceptado");
        assert_eq!(s.rtt_ms(), Some(60_000.0));
        let s = QualitySample::new(1.0, 10_000.0, Some(100.0)).expect("jitter de 10 s aceptado");
        assert_eq!(s.jitter_ms(), 10_000.0);
        assert_eq!(s.loss_pct(), 1.0);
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

        // Una muestra con un reloj anterior al último reporte no achica la ventana.
        let mut rezagado = QualityTracker::new(umbrales_test());
        rezagado.on_sample(&buena(), secs(10));
        rezagado.on_sample(&buena(), secs(3));
        assert_eq!(
            rezagado.level(Duration::from_millis(14_900)),
            QualityLevel::Buena
        );
        assert_eq!(rezagado.level(secs(15)), QualityLevel::SinDatos);

        // `reset` descarta el estado: vuelve a "Sin datos" aunque haya un reporte reciente.
        tracker.on_sample(&buena(), secs(6));
        assert_eq!(tracker.level(secs(6)), QualityLevel::Buena);
        tracker.reset();
        assert_eq!(tracker.level(secs(6)), QualityLevel::SinDatos);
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

    #[test]
    fn calidad_3_10_umbrales_desde_config_con_valores_de_produccion_por_defecto() {
        let config = Config::parse("video_fps: 30\nquality_loss_good_pct: 3\n");
        let esperado = QualityThresholds {
            loss_pct: [3.0, 10.0],
            ..QualityThresholds::default()
        };
        assert_eq!(
            QualityThresholds::from_config(&config),
            Ok(esperado.clone())
        );
        assert_eq!(
            QualityThresholds::from_config_or_default(&config),
            (esperado, None)
        );

        let vacia = Config::parse("video_fps: 30\n");
        assert_eq!(
            QualityThresholds::from_config(&vacia),
            Ok(QualityThresholds::default())
        );
    }

    #[test]
    fn calidad_3_11_umbrales_invalidos_se_rechazan_y_se_usan_los_de_produccion() {
        let casos = [
            ("quality_jitter_good_ms: -5\n", "quality_jitter_good_ms"),
            ("quality_rtt_bad_ms: abc\n", "quality_rtt_bad_ms"),
            (
                "quality_loss_good_pct: 20\nquality_loss_bad_pct: 10\n",
                "quality_loss_good_pct",
            ),
            (
                "quality_hysteresis_reports: 0\n",
                "quality_hysteresis_reports",
            ),
            ("quality_stale_secs: 0\n", "quality_stale_secs"),
        ];
        for (texto, clave) in casos {
            let config = Config::parse(texto);
            let err = QualityError::UmbralInvalido(clave);
            assert_eq!(
                QualityThresholds::from_config(&config),
                Err(err.clone()),
                "{texto:?}"
            );
            assert_eq!(
                QualityThresholds::from_config_or_default(&config),
                (QualityThresholds::default(), Some(err)),
                "{texto:?}"
            );
        }
        assert_eq!(
            QualityError::UmbralInvalido("quality_rtt_bad_ms").to_string(),
            "Umbral invalido: quality_rtt_bad_ms"
        );

        // Hallazgo 6: unos umbrales armados con NaN también se rechazan.
        let con_nan = QualityThresholds {
            loss_pct: [f64::NAN, 10.0],
            ..QualityThresholds::default()
        };
        assert_eq!(
            con_nan.validate(),
            Err(QualityError::UmbralInvalido("quality_loss_good_pct"))
        );
    }

    #[test]
    fn validate_rechaza_umbral_mala_no_finito() {
        let jitter_infinito = QualityThresholds {
            jitter_ms: [30.0, f64::INFINITY],
            ..QualityThresholds::default()
        };
        assert_eq!(
            jitter_infinito.validate(),
            Err(QualityError::UmbralInvalido("quality_jitter_bad_ms"))
        );

        let rtt_nan = QualityThresholds {
            rtt_ms: [150.0, f64::NAN],
            ..QualityThresholds::default()
        };
        assert_eq!(
            rtt_nan.validate(),
            Err(QualityError::UmbralInvalido("quality_rtt_bad_ms"))
        );

        // Buena igual a mala se acepta: no hay banda "Regular", pero los límites siguen definidos.
        let iguales = QualityThresholds {
            loss_pct: [5.0, 5.0],
            ..QualityThresholds::default()
        };
        assert_eq!(iguales.validate(), Ok(()));
    }

    #[test]
    fn from_config_rechaza_histeresis_y_tiempo_sin_datos_negativos() {
        for (texto, clave) in [
            (
                "quality_hysteresis_reports: -1\n",
                "quality_hysteresis_reports",
            ),
            ("quality_stale_secs: -2\n", "quality_stale_secs"),
        ] {
            assert_eq!(
                QualityThresholds::from_config(&Config::parse(texto)),
                Err(QualityError::UmbralInvalido(clave)),
                "{texto:?}"
            );
        }
    }

    #[test]
    fn from_config_rechaza_umbral_no_numerico() {
        assert_eq!(
            QualityThresholds::from_config(&Config::parse("quality_rtt_good_ms: true\n")),
            Err(QualityError::UmbralInvalido("quality_rtt_good_ms"))
        );
    }
}
