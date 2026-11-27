use reqwest::Client;
use serde_json::Value;

use crate::error::AppError;
use crate::models::NewsItem;

pub async fn top_stories(limit: usize) -> Result<Vec<NewsItem>, AppError> {
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| Client::new());
    let ids: Vec<u64> = client
        .get("https://hacker-news.firebaseio.com/v0/topstories.json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut items = Vec::new();
    for id in ids.into_iter().take(limit.max(1).min(20)) {
        let story: Value = match client
            .get(format!(
                "https://hacker-news.firebaseio.com/v0/item/{id}.json"
            ))
            .send()
            .await
            .and_then(|r| r.error_for_status())
        {
            Ok(response) => match response.json::<Value>().await {
                Ok(story) => story,
                Err(_) => continue,
            },
            Err(_) => continue,
        };
        let title = story["title"].as_str().unwrap_or("").to_string();
        if title.is_empty() {
            continue;
        }
        items.push(NewsItem {
            title,
            url: story["url"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={id}")),
            score: story["score"].as_i64().unwrap_or(0),
            by: story["by"].as_str().unwrap_or("").to_string(),
        });
    }
    Ok(items)
}

pub async fn top_headlines(limit: usize) -> String {
    match top_stories(limit).await {
        Ok(items) if !items.is_empty() => items
            .iter()
            .enumerate()
            .map(|(i, item)| format!("{}. {} ({} pts)", i + 1, item.title, item.score))
            .collect::<Vec<_>>()
            .join("\n"),
        Ok(_) => "No headlines available.".to_string(),
        Err(error) => format!("News unavailable: {error}"),
    }
}
