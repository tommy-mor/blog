mod counter;
mod md5;
mod posts;
mod presence;
mod runs;
mod templates;

use axum::{
    extract::{Path, State, WebSocketUpgrade},
    response::{IntoResponse, Redirect},
    routing::get,
    Router,
};
use std::sync::Arc;
use tower_http::services::ServeDir;

pub struct AppState {
    pub rooms: presence::Rooms,
    pub db: counter::Db,
}

pub type SharedState = Arc<AppState>;

async fn index(State(_state): State<SharedState>) -> impl IntoResponse {
    templates::index(&posts::load())
}

async fn post_page(Path(slug): Path<String>, State(state): State<SharedState>) -> impl IntoResponse {
    let posts = posts::load();
    // Claude's posts were first published without the `claude-` prefix.
    if !posts.iter().any(|p| p.slug == slug) {
        if let Some(p) = posts.iter().find(|p| p.by_claude() && p.hits_key() == slug) {
            return Redirect::permanent(&format!("/post/{}", p.slug)).into_response();
        }
    }
    match posts.into_iter().find(|p| p.slug == slug) {
        Some(post) => {
            counter::increment(&state.db, post.hits_key());
            let hits = counter::get_hits(&state.db, post.hits_key());
            let viewers = state.rooms.viewer_count(&slug);
            // Each hole renders every baked run, one <details> per model.
            // Marker spans are always spliced out: unbaked holes leave
            // nothing behind (raw !!! text must never reach the DOM).
            let spans = runs::marker_spans(&post.content);
            let mut content = post.content.clone();
            if !spans.is_empty() {
                let renders: Vec<String> = spans
                    .iter()
                    .enumerate()
                    .map(|(idx, _)| {
                        let hole = format!("h{}", idx + 1);
                        // Only md5-verified fresh runs render; stale
                        // bakes are skipped until rebaked.
                        let baked = runs::fresh_runs(&post.run_key, idx, &post.raw);
                        if baked.is_empty() {
                            String::new()
                        } else {
                            templates::runcell(&hole, &baked).into_string()
                        }
                    })
                    .collect();
                content = runs::splice(&post.content, &renders);
            }
            // Read markers second: files on disk may contain `!!!org/model!!!`
            // text of their own, and it must render as code, never as a hole.
            let (mut content, had_reads) = runs::splice_reads(&content);
            if had_reads {
                content.push_str(runs::HLJS_SCRIPTS);
            }
            templates::post_with(&post, &content, hits, viewers).into_response()
        }
        None => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

async fn ws_handler(
    Path(slug): Path<String>,
    State(state): State<SharedState>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| presence::handle(socket, slug, state))
}

#[tokio::main]
async fn main() {
    let state = Arc::new(AppState {
        rooms: presence::Rooms::default(),
        db: counter::open(&std::env::var("BLOG_DB").unwrap_or_else(|_| "data/counter.redb".into())),
    });

    let app = Router::new()
        .route("/", get(index))
        .route("/post/:slug", get(post_page))
        .route("/ws/:slug", get(ws_handler))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("listening on {addr}");
    axum::serve(listener, app).await.unwrap();
}
