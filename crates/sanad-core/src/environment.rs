//! SA-036 deterministic environment: solar position (NOAA approximation),
//! terrain height field, sample wind rose. No clock, no network: every
//! input is caller-supplied, outputs are pure functions (zero LLM math).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SunPosition {
    /// Degrees clockwise from true north.
    pub azimuth_deg: f64,
    /// Degrees above horizon (negative = below).
    pub altitude_deg: f64,
    pub declination_deg: f64,
    pub hour_angle_deg: f64,
    pub is_day: bool,
}

/// NOAA solar approximation. `hour_utc` fractional, `day_of_year` 1..=366.
pub fn sun_position(
    latitude_deg: f64,
    longitude_deg: f64,
    day_of_year: u32,
    hour_utc: f64,
) -> Result<SunPosition, String> {
    if !(-90.0..=90.0).contains(&latitude_deg) {
        return Err(format!("environment.latitude_out_of_range: {latitude_deg}"));
    }
    if !(-180.0..=180.0).contains(&longitude_deg) {
        return Err(format!(
            "environment.longitude_out_of_range: {longitude_deg}"
        ));
    }
    if !(1..=366).contains(&day_of_year) || !(0.0..24.0).contains(&hour_utc) {
        return Err("environment.date_time_out_of_range".into());
    }
    let gamma = 2.0 * std::f64::consts::PI / 365.0
        * (f64::from(day_of_year - 1) + (hour_utc - 12.0) / 24.0);
    let eq_time = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let time_offset = eq_time + 4.0 * longitude_deg; // minutes, UTC zone 0
    let true_solar_time = (hour_utc * 60.0 + time_offset).rem_euclid(1440.0);
    let mut hour_angle = true_solar_time / 4.0 - 180.0;
    if hour_angle < -180.0 {
        hour_angle += 360.0;
    }
    let lat = latitude_deg.to_radians();
    let ha = hour_angle.to_radians();
    let cos_zenith = (lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos()).clamp(-1.0, 1.0);
    let zenith = cos_zenith.acos();
    let altitude = 90.0 - zenith.to_degrees();
    let azimuth = ((lat.sin() * zenith.cos() - decl.sin()) / (lat.cos() * zenith.sin().max(1e-9)))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees();
    let azimuth = if hour_angle > 0.0 {
        (azimuth + 180.0).rem_euclid(360.0)
    } else {
        (540.0 - azimuth).rem_euclid(360.0)
    };
    Ok(SunPosition {
        azimuth_deg: azimuth,
        altitude_deg: altitude,
        declination_deg: decl.to_degrees(),
        hour_angle_deg: hour_angle,
        is_day: altitude > 0.0,
    })
}

/// Deterministic smooth terrain height (sum of sines, seed-phased).
pub fn terrain_height(x: f64, y: f64, amplitude: f64, seed: u32) -> f64 {
    let p = f64::from(seed % 360).to_radians();
    amplitude
        * (0.55 * (x * 0.045 + p).sin() * (y * 0.038 - p).cos()
            + 0.30 * (x * 0.11 - p).cos() * (y * 0.09 + p).sin()
            + 0.15 * ((x + y) * 0.21 + p).sin())
}

/// Sample wind rose (16 sectors, frequency %) — PLACEHOLDER data until a
/// weather source is connected; labelled as such in the UI.
pub fn sample_wind_rose() -> [f64; 16] {
    [
        9.0, 7.0, 6.0, 5.0, 4.0, 4.0, 5.0, 6.0, 7.0, 6.0, 5.0, 5.0, 6.0, 8.0, 9.0, 8.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equator_equinox_noon_sun_overhead() {
        // Day 80 ≈ equinox, lon 0, 12:00 UTC: altitude near 90, decl ≈ 0.
        let s = sun_position(0.0, 0.0, 80, 12.0).unwrap();
        assert!(s.altitude_deg > 85.0, "alt {}", s.altitude_deg);
        assert!(s.declination_deg.abs() < 2.0);
        assert!(s.is_day);
    }
    #[test]
    fn cairo_summer_noon_higher_than_winter() {
        // Cairo 30.04N 31.24E; solar noon ≈ 09:55 UTC.
        let summer = sun_position(30.04, 31.24, 172, 9.92).unwrap();
        let winter = sun_position(30.04, 31.24, 355, 9.92).unwrap();
        assert!(summer.altitude_deg > 75.0, "summer {}", summer.altitude_deg);
        assert!(winter.altitude_deg < 45.0, "winter {}", winter.altitude_deg);
        assert!((summer.azimuth_deg - 180.0).abs() < 15.0);
    }
    #[test]
    fn morning_sun_in_east_night_below_horizon() {
        let morning = sun_position(30.04, 31.24, 80, 5.0).unwrap(); // 07:00 Cairo
        assert!(
            morning.azimuth_deg > 60.0 && morning.azimuth_deg < 140.0,
            "az {}",
            morning.azimuth_deg
        );
        let night = sun_position(30.04, 31.24, 80, 22.0).unwrap();
        assert!(!night.is_day && night.altitude_deg < 0.0);
        assert!(sun_position(91.0, 0.0, 80, 12.0).is_err());
    }
    #[test]
    fn terrain_deterministic_and_bounded() {
        assert_eq!(
            terrain_height(3.0, 4.0, 2.0, 7),
            terrain_height(3.0, 4.0, 2.0, 7)
        );
        for i in 0..50 {
            assert!(terrain_height(f64::from(i), f64::from(i * 2), 3.0, 1).abs() <= 3.0);
        }
        assert!((sample_wind_rose().iter().sum::<f64>() - 100.0).abs() < 0.01);
    }
}
