//! Serve Markdown to AI agents in Laravel for Rust: a middleware that converts `text/html`
//! responses to `text/markdown` when the client's `Accept` prefers it, keeping only the main
//! content, with YAML front matter (title, url) and an optional `Content-Signal` header.

use laravel::axum::body::{Body, to_bytes};
use laravel::config::{Config, Env};
use laravel::container::{Inject, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::http::{Next, Request, Response, middleware};
use scraper::{Html, Selector};

/// Package config, read from `MARKDOWN_FOR_AGENTS_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownForAgents {
    /// `MARKDOWN_FOR_AGENTS_ENABLED`, default true.
    pub enabled: bool,
    /// Element holding the page content, default `main` (falls back to `body`).
    pub element: String,
    /// Elements dropped before conversion.
    pub remove_nodes: Vec<String>,
    /// Prepend `---\ntitle: ..\nurl: ..\n---`. Default true.
    pub front_matter: bool,
    /// `Content-Signal` header value (e.g. `ai-train=no, search=yes`). `MARKDOWN_FOR_AGENTS_CONTENT_SIGNAL`.
    pub content_signal: Option<String>,
    /// Paths never converted; a trailing `*` matches a prefix.
    pub except: Vec<String>,
}

impl Default for MarkdownForAgents {
    fn default() -> Self {
        Self {
            enabled: true,
            element: "main".into(),
            remove_nodes: [
                "script", "style", "noscript", "svg", "template", "form", "button", "iframe",
                "nav", "footer",
            ]
            .map(String::from)
            .to_vec(),
            front_matter: true,
            content_signal: None,
            except: Vec::new(),
        }
    }
}

impl MarkdownForAgents {
    /// Convert a page's main content to Markdown (with front matter when enabled).
    #[must_use]
    pub fn convert(&self, html: &str, url: Option<&str>) -> String {
        let document = Html::parse_document(html);
        let content = [self.element.as_str(), "body"]
            .iter()
            .filter_map(|tag| Selector::parse(tag).ok())
            .find_map(|selector| document.select(&selector).next().map(|e| e.html()))
            .unwrap_or_else(|| html.to_owned());

        let converter = htmd::HtmlToMarkdown::builder()
            .skip_tags(self.remove_nodes.iter().map(String::as_str).collect())
            .build();
        let markdown = converter.convert(&content).unwrap_or_default();
        let markdown = tidy(&markdown);

        if !self.front_matter {
            return markdown;
        }
        let title = Selector::parse("title")
            .ok()
            .and_then(|s| document.select(&s).next())
            .map(|t| t.text().collect::<String>().trim().to_owned())
            .unwrap_or_default();
        // A JSON string is a valid YAML scalar, so titles with ":" stay safe.
        let mut front = format!(
            "---\ntitle: {}\n",
            serde_json::to_string(&title).unwrap_or_default()
        );
        if let Some(url) = url {
            front.push_str(&format!("url: {url}\n"));
        }
        format!("{front}---\n\n{markdown}")
    }

    fn excluded(&self, path: &str) -> bool {
        let path = path.trim_start_matches('/');
        self.except.iter().any(|pattern| {
            let pattern = pattern.trim_start_matches('/');
            pattern
                .strip_suffix('*')
                .map_or(pattern == path, |prefix| path.starts_with(prefix))
        })
    }
}

/// Trim line ends, collapse 3+ newlines to a blank line, end with one newline.
fn tidy(markdown: &str) -> String {
    let mut out = String::new();
    let mut blanks = 0;
    for line in markdown.lines().map(str::trim_end) {
        if line.is_empty() {
            blanks += 1;
            if blanks > 1 {
                continue;
            }
        } else {
            blanks = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    format!("{}\n", out.trim())
}

/// Middleware: convert `GET` HTML responses to Markdown for clients preferring `text/markdown`.
/// Adds `Vary: Accept` to every HTML response it inspects.
#[middleware]
pub async fn negotiate_markdown(
    config: Inject<MarkdownForAgents>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let applies = config.enabled
        && request.method() == laravel::axum::http::Method::GET
        && !config.excluded(request.path());
    let wants_markdown = request.prefers(&["text/html", "text/markdown"]) == Some("text/markdown");
    let url = request.url();
    let response = next.run(request).await;

    let is_html = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/html"));
    if !applies || !is_html {
        return Ok(response);
    }
    let mut response = response.with_header("vary", "Accept");
    if response.status() != 200 || !wants_markdown {
        return Ok(response);
    }

    let (mut parts, body) = std::mem::take(&mut response).into_http().into_parts();
    // ponytail: buffers the whole page; HTML pages are small enough.
    let bytes = to_bytes(body, usize::MAX).await.unwrap_or_default();
    let markdown = config.convert(&String::from_utf8_lossy(&bytes), Some(&url));
    parts.headers.remove("content-length");
    parts.headers.remove("etag");
    let mut response = Response::from_http(laravel::axum::http::Response::from_parts(
        parts,
        Body::from(markdown),
    ))
    .with_header("content-type", "text/markdown; charset=utf-8");
    if let Some(signal) = config.content_signal.as_deref().filter(|s| !s.is_empty()) {
        response = response.with_header("content-signal", signal);
    }
    Ok(response)
}

/// Reads `MARKDOWN_FOR_AGENTS_*` env vars and registers a shared [`MarkdownForAgents`].
pub struct MarkdownForAgentsServiceProvider;

impl ServiceProvider for MarkdownForAgentsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = MarkdownForAgents::default();
        config.set(MarkdownForAgents {
            enabled: env
                .get("MARKDOWN_FOR_AGENTS_ENABLED")
                .unwrap_or(defaults.enabled),
            content_signal: env
                .get::<String>("MARKDOWN_FOR_AGENTS_CONTENT_SIGNAL")
                .filter(|s| !s.is_empty()),
            ..defaults
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<MarkdownForAgents>().clone();
        app.instance(config);
    }
}
