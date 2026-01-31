use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;
use scraper::{Html, Selector};
use tracing::debug;

#[derive(Debug)]
pub struct CityNotFoundError {
    pub city: String,
}

impl std::fmt::Display for CityNotFoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "City '{}' not found in Numbeo data", self.city)
    }
}

impl std::error::Error for CityNotFoundError {}

pub async fn fetch_numbeo_cities() -> Result<String, reqwest::Error> {
    reqwest::get("https://www.numbeo.com/quality-of-life/rankings.jsp")
        .await?
        .error_for_status()?
        .text()
        .await
}

pub fn extract_city_index(html: &str, city: &str) -> Result<(String, String), CityNotFoundError> {
    let city_data = extract_all_cities(html);

    let matcher = SkimMatcherV2::default();
    let mut best_match: Option<(i64, String)> = None;

    for (city_name, _) in &city_data {
        if let Some(score) = matcher.fuzzy_match(city_name, city) {
            if best_match.is_none() || score > best_match.as_ref().unwrap().0 {
                best_match = Some((score, city_name.clone()));
            }
        }
    }

    if let Some((score, matched_city)) = best_match {
        debug!(
            "Matched '{}' to '{}' with score {}",
            city, matched_city, score
        );
        for (city_name, index) in &city_data {
            if city_name == &matched_city {
                return Ok((matched_city.clone(), index.clone()));
            }
        }
    }

    Err(CityNotFoundError {
        city: city.to_string(),
    })
}

pub fn extract_all_cities(html: &str) -> Vec<(String, String)> {
    let document = Html::parse_document(html);

    let rows_selector = Selector::parse("#t2 > tbody > tr").unwrap();
    let country_selector = Selector::parse(".cityOrCountryInIndicesTable").unwrap();
    let index_selector = Selector::parse(".cityOrCountryInIndicesTable + td").unwrap();

    let mut city_data: Vec<(String, String)> = Vec::new();
    for tr in document.select(&rows_selector) {
        let city_name: String = match tr.select(&country_selector).next() {
            Some(element) => element.text().collect(),
            None => continue,
        };

        let index: String = tr
            .select(&index_selector)
            .next()
            .map(|el| el.text().collect())
            .unwrap_or_default();

        city_data.push((city_name.trim().to_string(), index.trim().to_string()));
    }

    city_data
}
