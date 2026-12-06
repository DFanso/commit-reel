use axum::{body::Body, http::{Request, StatusCode}};
use reel_api::{app, testutil::test_state};
use tower::ServiceExt;

#[tokio::test]
async fn health_ok() {
    let res = app(test_state())
        .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let b = axum::body::to_bytes(res.into_body(), 1024).await.unwrap();
    assert_eq!(&b[..], b"ok");
}
