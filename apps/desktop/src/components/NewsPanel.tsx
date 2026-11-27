import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { NewsItem } from "../types";

export function NewsPanel() {
  const [news, setNews] = useState<NewsItem[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .getNews()
      .then(setNews)
      .catch((reason) => setError(reason instanceof Error ? reason.message : String(reason)));
  }, []);

  return (
    <section className="panel">
      <header className="panel-head">
        <div>
          <h2>Signal</h2>
          <p>Technology headlines</p>
        </div>
      </header>
      <ul className="list news-list">
        {news.length === 0 && <li className="empty">Headlines unavailable offline.</li>}
        {news.map((item, index) => (
          <li key={`${item.url}-${index}`}>
            <a href={item.url} target="_blank" rel="noreferrer">
              <span className="news-rank">{String(index + 1).padStart(2, "0")}</span>
              {item.title}
            </a>
            {typeof item.score === "number" && <small>{item.score} pts</small>}
          </li>
        ))}
      </ul>
      {error && <p className="error">{error}</p>}
    </section>
  );
}
