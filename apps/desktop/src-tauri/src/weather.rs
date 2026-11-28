use reqwest::{Client, Url};
use serde_json::Value;

use crate::error::AppError;

/// Current conditions and a short outlook from Open-Meteo. No API key needed.
pub async fn lookup(city: &str, units: &str) -> Result<String, AppError> {
    let city = city.trim();
    if city.is_empty() {
        return Err(AppError::InvalidInput("get_weather requires a city".into()));
    }
    let imperial = units.eq_ignore_ascii_case("imperial")
        || units.eq_ignore_ascii_case("fahrenheit")
        || units.eq_ignore_ascii_case("f");
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("JARVIS/0.1")
        .build()
        .unwrap_or_else(|_| Client::new());

    let geo_url = Url::parse_with_params(
        "https://geocoding-api.open-meteo.com/v1/search",
        &[
            ("name", city),
            ("count", "1"),
            ("language", "en"),
            ("format", "json"),
        ],
    )
    .map_err(|error| AppError::Tool(error.to_string()))?;
    let geo: Value = client
        .get(geo_url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let Some(place) = geo["results"].as_array().and_then(|items| items.first()) else {
        return Ok(format!(
            "I couldn't find \"{city}\". Try a nearby city or spell it differently."
        ));
    };

    let latitude = place["latitude"].as_f64().unwrap_or(0.0);
    let longitude = place["longitude"].as_f64().unwrap_or(0.0);
    let location = format_location(place, city);

    let forecast_url = Url::parse_with_params(
        "https://api.open-meteo.com/v1/forecast",
        &[
            ("latitude", latitude.to_string().as_str()),
            ("longitude", longitude.to_string().as_str()),
            (
                "current",
                "temperature_2m,relative_humidity_2m,apparent_temperature,weather_code,wind_speed_10m,is_day",
            ),
            (
                "daily",
                "temperature_2m_max,temperature_2m_min,precipitation_probability_max",
            ),
            ("timezone", "auto"),
            ("forecast_days", "2"),
            ("temperature_unit", if imperial { "fahrenheit" } else { "celsius" }),
            ("wind_speed_unit", if imperial { "mph" } else { "kmh" }),
        ],
    )
    .map_err(|error| AppError::Tool(error.to_string()))?;
    let forecast: Value = client
        .get(forecast_url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let current = &forecast["current"];
    let temp_unit = if imperial { "°F" } else { "°C" };
    let wind_unit = if imperial { "mph" } else { "km/h" };
    let temperature = current["temperature_2m"].as_f64().unwrap_or(0.0);
    let feels_like = current["apparent_temperature"].as_f64();
    let humidity = current["relative_humidity_2m"].as_i64().unwrap_or(0);
    let wind = current["wind_speed_10m"].as_f64().unwrap_or(0.0);
    let condition = describe_code(current["weather_code"].as_i64().unwrap_or(0));

    let mut output = format!(
        "Weather in {location}: {temperature:.1}{temp_unit}, {condition}. Humidity {humidity}%, wind {wind:.1} {wind_unit}."
    );
    if let Some(feels) = feels_like {
        output.push_str(&format!(" Feels like {feels:.1}{temp_unit}."));
    }

    if let Some(daily) = forecast["daily"].as_object() {
        let highs = daily["temperature_2m_max"].as_array();
        let lows = daily["temperature_2m_min"].as_array();
        let rain = daily["precipitation_probability_max"].as_array();
        for (index, label) in ["Today", "Tomorrow"].iter().enumerate() {
            let Some(high) = highs.and_then(|items| items.get(index)).and_then(Value::as_f64) else {
                continue;
            };
            let low = lows
                .and_then(|items| items.get(index))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let chance = rain
                .and_then(|items| items.get(index))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            output.push_str(&format!(
                " {label}: {low:.0}–{high:.0}{temp_unit}, {chance}% chance of precipitation."
            ));
        }
    }
    output.push_str(" Source: Open-Meteo.");
    Ok(output)
}

fn format_location(place: &Value, fallback: &str) -> String {
    let name = place["name"].as_str().unwrap_or(fallback);
    let region = place["admin1"].as_str().unwrap_or("");
    let country = place["country"].as_str().unwrap_or("");
    let mut parts = vec![name.to_string()];
    if !region.is_empty() && !region.eq_ignore_ascii_case(name) {
        parts.push(region.to_string());
    }
    if !country.is_empty() {
        parts.push(country.to_string());
    }
    parts.join(", ")
}

fn describe_code(code: i64) -> &'static str {
    match code {
        0 => "clear sky",
        1 => "mainly clear",
        2 => "partly cloudy",
        3 => "overcast",
        45 | 48 => "foggy",
        51 | 53 | 55 => "light drizzle",
        56 | 57 => "freezing drizzle",
        61 | 63 | 65 => "rain",
        66 | 67 => "freezing rain",
        71 | 73 | 75 => "snow",
        77 => "snow grains",
        80 | 81 | 82 => "rain showers",
        85 | 86 => "snow showers",
        95 => "thunderstorms",
        96 | 99 => "thunderstorms with hail",
        _ => "unsettled conditions",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_weather_codes() {
        assert_eq!(describe_code(0), "clear sky");
        assert_eq!(describe_code(3), "overcast");
        assert_eq!(describe_code(95), "thunderstorms");
        assert_eq!(describe_code(999), "unsettled conditions");
    }

    #[test]
    fn builds_readable_location() {
        let place: Value = serde_json::from_str(
            r#"{"name":"London","admin1":"England","country":"United Kingdom"}"#,
        )
        .expect("valid json");
        assert_eq!(
            format_location(&place, "London"),
            "London, England, United Kingdom"
        );
    }

    #[test]
    #[ignore = "requires network"]
    fn live_lookup_returns_report() {
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let report = runtime
            .block_on(lookup("London", "metric"))
            .expect("live weather lookup");
        println!("{report}");
        assert!(report.contains("Weather in London"));
        assert!(report.contains("Source: Open-Meteo."));
    }
}
