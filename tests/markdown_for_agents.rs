use laravel::Application;
use laravel::config::Env;
use laravel::testing::MakesHttpRequests;
use laravel_rust_markdown_for_agents::{
    MarkdownForAgents, MarkdownForAgentsServiceProvider, negotiate_markdown,
};

const PAGE: &str = r#"<!doctype html><html><head><title>Docs: Intro</title></head><body>
<nav>menu</nav><main><h1>Intro</h1><p>Hello <b>agents</b>.</p><script>x()</script>


<p>Bye</p></main><footer>foot</footer></body></html>"#;

#[test]
fn converts_main_with_front_matter() {
    let md = MarkdownForAgents::default().convert(PAGE, Some("https://x.test/docs"));
    assert_eq!(
        md,
        "---\ntitle: \"Docs: Intro\"\nurl: https://x.test/docs\n---\n\n# Intro\n\nHello **agents**.\n\nBye\n"
    );
    let plain = MarkdownForAgents {
        front_matter: false,
        ..MarkdownForAgents::default()
    };
    assert!(plain.convert(PAGE, None).starts_with("# Intro"));
}

fn app() -> Application {
    let env = Env::from_iter::<Vec<(String, String)>>(vec![
        (
            "APP_KEY".into(),
            "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
        ),
        (
            "MARKDOWN_FOR_AGENTS_CONTENT_SIGNAL".into(),
            "ai-train=no".into(),
        ),
    ]);
    Application::configure()
        .replace_env(env)
        .with_providers(|providers| {
            providers.add(MarkdownForAgentsServiceProvider);
        })
        .with_routing(|route, _| {
            route.web(|route| {
                route
                    .get("/docs", || async { laravel::axum::response::Html(PAGE) })
                    .middleware(negotiate_markdown);
            });
        })
        .create()
}

#[tokio::test]
async fn negotiates_on_accept() {
    let app = app();
    let md = app.get("/docs").header("accept", "text/markdown").await;
    md.assert_ok()
        .assert_header("content-type", "text/markdown; charset=utf-8")
        .assert_header("content-signal", "ai-train=no")
        .assert_header("vary", "Accept");
    assert!(md.text().contains("# Intro"));

    let html = app.get("/docs").header("accept", "text/html").await;
    html.assert_ok().assert_header("vary", "Accept");
    assert!(html.text().contains("<main>"));
}
