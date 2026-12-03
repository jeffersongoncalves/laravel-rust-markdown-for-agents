![Laravel Rust Markdown for Agents](banners/laravel-rust-markdown-for-agents.png)

# Laravel Rust Markdown for Agents

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-markdown-for-agents?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-markdown-for-agents/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-markdown-for-agents/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-markdown-for-agents/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-markdown-for-agents?style=flat-square)](LICENSE.md)

Serve Markdown to AI agents from [Laravel for Rust](https://laravel.com/rust). A middleware converts `text/html` responses to `text/markdown` when the client's `Accept` header prefers Markdown. It keeps only the page's main content, adds YAML front matter (title, URL) and can send a `Content-Signal` header. Browsers keep getting HTML.

Rust port of [jeffersongoncalves/laravel-markdown-for-agents](https://github.com/jeffersongoncalves/laravel-markdown-for-agents).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-markdown-for-agents = { git = "https://github.com/jeffersongoncalves/laravel-rust-markdown-for-agents" }
```

```rust
use laravel_rust_markdown_for_agents::{MarkdownForAgentsServiceProvider, negotiate_markdown};

Application::configure()
    .with_providers(|providers| {
        providers.add(MarkdownForAgentsServiceProvider);
    })
    .with_routing(|route, _| {
        route.web(|route| {
            route.get("/docs", docs).middleware(negotiate_markdown);
        });
    })
```

```bash
curl -H "Accept: text/markdown" https://example.com/docs
```

```markdown
---
title: "Docs: Intro"
url: https://example.com/docs
---

# Intro

Hello **agents**.
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `MARKDOWN_FOR_AGENTS_ENABLED` | `true` | |
| `MARKDOWN_FOR_AGENTS_CONTENT_SIGNAL` | — | `Content-Signal` header, e.g. `ai-train=no, search=yes` |

The `MarkdownForAgents` config section also has:

- `element`: the element holding the content (`main`, falling back to `body`);
- `remove_nodes`: elements dropped before conversion (`script`, `style`, `noscript`, `svg`, `template`, `form`, `button`, `iframe`, `nav`, `footer`);
- `front_matter`: whether to add the front matter (`true`);
- `except`: paths never converted (a trailing `*` matches a prefix).

## Behaviour

- Only `GET` requests with a `200` `text/html` response are converted.
- Every inspected HTML response gets `Vary: Accept`, so caches keep both variants apart.
- The Markdown response drops `Content-Length` and `ETag` and is sent as `text/markdown; charset=utf-8`.
- `MarkdownForAgents::convert(html, url)` is public for use outside the middleware.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
