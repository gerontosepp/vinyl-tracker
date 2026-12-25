//! Contract tests: a mock backend answers with the shared `vinyl-api-types` (serialized exactly
//! like the real backend) and the MCP tools must report the backend data correctly.

use super::VinylMcpServer;
use crate::client::VinylApiClient;
use crate::models::*;
use axum::{
    Json, Router,
    extract::{Path, Query},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{delete, get, patch, post},
};
use rmcp::handler::server::wrapper::Parameters;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use vinyl_api_types::{
    analytics::CollectionValueData,
    collection::{BasicInformation, CollectionNote},
    discogs::{DiscogsArtist, DiscogsPagination, DiscogsSearchResult},
    record::{CandidateMatch, RecordSource},
    scan::{DiscogsMatchDto, TrackedRecordDto},
    storage::{
        MediaLayoutDto, StorageCompartmentDto, StorageMedia, StorageMoveDto, StorageNeighborsDto,
        StorageRecordRefDto, StorageSlotDto, StorageUnitLayoutDto,
    },
    want_to_have::{
        MarketplaceStatsDto, PurchaseSourcesDto, ShopLinkDto, VinylVersionDto, WantToHaveItemDto,
    },
};

fn sync_result() -> SyncResultDto {
    SyncResultDto {
        status: "SUCCESS".to_string(),
        added: 3,
        updated: 2,
        removed: 1,
        total: 120,
        placement: None,
    }
}

fn tracked_record() -> TrackedRecordDto {
    TrackedRecordDto {
        discogs_id: 42,
        title: "Kind of Blue".to_string(),
        artist: "Miles Davis".to_string(),
        thumb_url: None,
    }
}

fn slot(compartment: i32) -> StorageSlotDto {
    StorageSlotDto {
        unit_id: Some(3),
        unit_name: Some("Kallax-1".to_string()),
        compartment: Some(compartment),
        row: Some(1),
        column: Some(compartment),
        oversized: false,
        unplaced: false,
    }
}

fn record_ref(discogs_id: i64, artist: &str, title: &str) -> StorageRecordRefDto {
    StorageRecordRefDto {
        discogs_id,
        artist: Some(artist.to_string()),
        title: title.to_string(),
    }
}

fn placement(discogs_id: i64) -> StoragePlacementDto {
    StoragePlacementDto {
        discogs_id,
        slot: slot(2),
        neighbors: StorageNeighborsDto {
            previous: Some(record_ref(10, "Can", "Tago Mago")),
            next: Some(record_ref(11, "Cure", "Disintegration")),
        },
        moves: vec![StorageMoveDto {
            record: record_ref(12, "Cream", "Disraeli Gears"),
            from: slot(2),
            to: slot(3),
        }],
    }
}

fn collection_release(storage: Option<StorageSlotDto>) -> CollectionRelease {
    CollectionRelease {
        source: Default::default(),
        id: 42,
        instance_id: 4200,
        listen_count: 3,
        date_added: "2026-10-01T10:00:00Z".to_string(),
        rating: None,
        basic_information: BasicInformation {
            id: 42,
            title: "Kind of Blue".to_string(),
            artists: vec![DiscogsArtist {
                name: "Miles Davis".to_string(),
                id: None,
            }],
            year: Some(1959),
            thumb_url: Some("https://i.discogs.com/kind-of-blue.jpg".to_string()),
            cover_image: None,
            tracklist: None,
            formats: None,
            labels: None,
            genres: vec!["Jazz".to_string()],
            styles: Vec::new(),
            format: "LP".to_string(),
            lowest_price: None,
            median_price: None,
        },
        media_condition: None,
        sleeve_condition: None,
        last_played_at: None,
        notes: Some(vec![CollectionNote {
            field_id: Some(1),
            value: Some("Near Mint (NM or M-)".to_string()),
        }]),
        sort_key: None,
        storage,
    }
}

fn storage_layout() -> StorageLayoutDto {
    StorageLayoutDto {
        media: vec![MediaLayoutDto {
            media: StorageMedia::Vinyl,
            units: vec![StorageUnitLayoutDto {
                id: 3,
                name: "Kallax-1".to_string(),
                type_name: "Kallax 1×4".to_string(),
                rows: 1,
                columns: 4,
                compartments: vec![StorageCompartmentDto {
                    number: 1,
                    row: 1,
                    column: 1,
                    capacity: 70,
                    used: 64,
                    count: 60,
                    first_artist: Some("ABBA".to_string()),
                    last_artist: Some("Beatles".to_string()),
                    oversized: false,
                }],
            }],
            unplaced_count: 2,
        }],
    }
}

fn record_detail(discogs_id: i64, title: &str, source: RecordSource) -> RecordDetailDto {
    serde_json::from_value(serde_json::json!({
        "id": 1,
        "discogs_id": discogs_id,
        "title": title,
        "artist": "Die Sterne",
        "genres": [],
        "in_collection": true,
        "listen_count": 2,
        "listen_history": [],
        "tracklist": [],
        "format": "LP",
        "formats": [],
        "labels": [],
        "source": source,
    }))
    .unwrap()
}

fn label_photo(id: i64, status: LabelPhotoStatus, discogs_id: Option<i64>) -> LabelPhotoDto {
    LabelPhotoDto {
        id,
        status,
        discogs_id,
        created_at: "2026-10-22T09:00:00Z".to_string(),
        processed_at: None,
        identify_state: None,
        suggestion: None,
        identify_error: None,
        identify_provider: None,
        identify_model: None,
        label_reading: None,
    }
}

fn want_item(id: i64, discogs_id: i64) -> WantToHaveItemDto {
    WantToHaveItemDto {
        id,
        discogs_id,
        title: "Phaedra".to_string(),
        artist: "Tangerine Dream".to_string(),
        year: Some("1974".to_string()),
        thumb_url: None,
        format: Some("LP".to_string()),
        genres: vec!["Electronic".to_string()],
        created_at: "2026-11-05T09:00:00+00:00".to_string(),
    }
}

fn sources_dto() -> PurchaseSourcesDto {
    let version =
        |release_id: i64, is_wanted: bool, stats: Option<MarketplaceStatsDto>| VinylVersionDto {
            release_id,
            title: format!("Phaedra v{release_id}"),
            label: Some("Virgin".to_string()),
            catno: Some("V 2010".to_string()),
            country: Some("UK".to_string()),
            released: Some("1974".to_string()),
            format: Some("LP".to_string()),
            thumb: None,
            is_wanted,
            marketplace_url: format!("https://www.discogs.com/sell/release/{release_id}"),
            stats,
        };
    PurchaseSourcesDto {
        discogs_id: 777,
        master_id: Some(55),
        currency: "EUR".to_string(),
        versions: vec![
            version(
                777,
                true,
                Some(MarketplaceStatsDto {
                    release_id: 777,
                    lowest_price: Some(18.5),
                    currency: Some("EUR".to_string()),
                    num_for_sale: 4,
                    blocked_from_sale: false,
                }),
            ),
            version(101, false, None),
        ],
        total_versions: 2,
        truncated: false,
        shop_links: vec![ShopLinkDto {
            shop: "ebay".to_string(),
            name: "eBay".to_string(),
            url: "https://www.ebay.de/sch/i.html?_nkw=Phaedra".to_string(),
        }],
    }
}

fn not_found_problem() -> axum::response::Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({
            "type": "about:blank", "title": "Not Found", "status": 404,
            "detail": "Release is not a version of this entry"
        })),
    )
        .into_response()
}

async fn mock_backend() -> VinylMcpServer {
    let app = Router::new()
        .route(
            "/api/want-to-have",
            get(|| async { Json(vec![want_item(5, 777)]) }).post(
                |Json(body): Json<serde_json::Value>| async move {
                    match body["discogs_id"].as_i64() {
                        Some(888) => (
                            StatusCode::CONFLICT,
                            Json(serde_json::json!({
                                "type": "about:blank", "title": "Conflict", "status": 409,
                                "detail": "Record is already in your collection"
                            })),
                        )
                            .into_response(),
                        Some(999) => (
                            StatusCode::BAD_REQUEST,
                            Json(serde_json::json!({
                                "type": "about:blank", "title": "Bad Request", "status": 400,
                                "detail": "Discogs token is not configured"
                            })),
                        )
                            .into_response(),
                        Some(id) => (StatusCode::CREATED, Json(want_item(6, id))).into_response(),
                        None => StatusCode::BAD_REQUEST.into_response(),
                    }
                },
            ),
        )
        .route(
            "/api/want-to-have/{id}/sources",
            get(|Path(id): Path<i64>| async move {
                if id == 5 {
                    Json(sources_dto()).into_response()
                } else {
                    not_found_problem()
                }
            }),
        )
        .route(
            "/api/want-to-have/{id}/sources/{release_id}/stats",
            get(|Path((id, release_id)): Path<(i64, i64)>| async move {
                if id == 5 && release_id == 101 {
                    Json(MarketplaceStatsDto {
                        release_id,
                        lowest_price: Some(24.0),
                        currency: Some("EUR".to_string()),
                        num_for_sale: 2,
                        blocked_from_sale: false,
                    })
                    .into_response()
                } else {
                    not_found_problem()
                }
            }),
        )
        .route(
            "/api/want-to-have/{id}",
            delete(|Path(id): Path<i64>| async move {
                if id == 5 {
                    StatusCode::NO_CONTENT
                } else {
                    StatusCode::NOT_FOUND
                }
            }),
        )
        .route(
            "/api/discogs/search",
            get(|Query(query): Query<HashMap<String, String>>| async move {
                // Echo the received criteria so the test sees what was passed on
                let mut criteria: Vec<String> =
                    query.iter().map(|(k, v)| format!("{k}={v}")).collect();
                criteria.sort();
                Json(DiscogsSearchResponse {
                    pagination: DiscogsPagination {
                        page: 1,
                        pages: 1,
                        per_page: 50,
                        items: 1,
                    },
                    results: vec![DiscogsSearchResult {
                        id: 804,
                        title: criteria.join("&"),
                        thumb: None,
                        cover_image: None,
                        year: Some("1973".to_string()),
                        format: None,
                        genre: None,
                        style: None,
                        barcode: None,
                        catno: Some("SHVL 804".to_string()),
                        label: Some(vec!["Harvest".to_string()]),
                        country: Some("UK".to_string()),
                        type_name: Some("release".to_string()),
                    }],
                })
            }),
        )
        .route(
            "/api/label-photos",
            get(|Query(query): Query<HashMap<String, String>>| async move {
                assert_eq!(query.get("status").map(String::as_str), Some("pending"));
                let limit: usize = query["limit"].parse().unwrap();
                let photos: Vec<LabelPhotoDto> = [5, 6, 7]
                    .into_iter()
                    .take(limit)
                    .map(|id| label_photo(id, LabelPhotoStatus::Pending, None))
                    .collect();
                Json(LabelPhotosDto {
                    photos,
                    pending_count: 3,
                })
            }),
        )
        .route(
            "/api/label-photos/{id}/image",
            get(
                |Path(id): Path<i64>, Query(q): Query<HashMap<String, String>>| async move {
                    let max_edge = q.get("max_edge").cloned().unwrap_or_default();
                    (
                        [("content-type", "image/jpeg")],
                        format!("jpeg-{id}-edge-{max_edge}"),
                    )
                },
            ),
        )
        .route(
            "/api/label-photos/{id}",
            patch(
                |Path(id): Path<i64>, Json(req): Json<UpdateLabelPhotoRequest>| async move {
                    if id == 404 {
                        StatusCode::NOT_FOUND.into_response()
                    } else {
                        Json(label_photo(id, req.status, req.discogs_id)).into_response()
                    }
                },
            ),
        )
        .route(
            "/api/collection/sync",
            post(|| async { Json(sync_result()) }),
        )
        .route(
            "/api/records/manual",
            post(|Json(req): Json<ManualRecordRequest>| async move {
                if req.title.trim().is_empty() {
                    return (StatusCode::BAD_REQUEST, "title is required").into_response();
                }
                let record = record_detail(-7, &req.title, RecordSource::Manual);
                (
                    StatusCode::CREATED,
                    Json(ManualRecordCreatedDto {
                        record,
                        placement: Some(placement(-7)),
                    }),
                )
                    .into_response()
            }),
        )
        .route(
            "/api/records/{id}/discogs-candidates",
            get(|Path(id): Path<i64>| async move {
                let candidates = if id == -7 {
                    vec![DiscogsCandidateDto {
                        discogs_id: 1001,
                        artist: Some("Die Sterne".to_string()),
                        title: "Posen".to_string(),
                        year: Some("1996".to_string()),
                        country: Some("Germany".to_string()),
                        label: Some("L'age D'or".to_string()),
                        catno: Some("LADO 17053".to_string()),
                        format: Some("Vinyl, LP".to_string()),
                        thumb_url: None,
                        matched_by: CandidateMatch::Barcode,
                        in_collection: vec![555],
                    }]
                } else {
                    vec![]
                };
                Json(candidates)
            }),
        )
        .route(
            "/api/records/{id}/takeover",
            post(
                |Path(_id): Path<i64>, Json(req): Json<TakeoverRequest>| async move {
                    if req.mode == TakeoverMode::Merge && req.target_instance_id.is_none() {
                        return (
                            StatusCode::BAD_REQUEST,
                            "choose one of the instances 555, 556",
                        )
                            .into_response();
                    }
                    Json(TakeoverResultDto {
                        record: record_detail(req.release_id, "Posen", RecordSource::Discogs),
                        instance_id: req.target_instance_id.unwrap_or(900),
                        mode: req.mode,
                        placement: None,
                    })
                    .into_response()
                },
            ),
        )
        .route(
            "/api/collection/releases/{id}",
            post(|Path(id): Path<i64>| async move {
                Json(SyncResultDto {
                    placement: Some(placement(id)),
                    ..sync_result()
                })
            }),
        )
        .route(
            "/api/collection",
            get(|Query(query): Query<HashMap<String, String>>| async move {
                // Only the copy in compartment 2 matches the storage filter
                let filtered = query.get("storage_unit").map(String::as_str) == Some("3")
                    && query.get("compartment").map(String::as_str) == Some("2");
                Json(CollectionResponse {
                    releases: vec![collection_release(filtered.then(|| slot(2)))],
                    pagination: DiscogsPagination {
                        page: 1,
                        pages: 1,
                        per_page: 50,
                        items: 1,
                    },
                })
            }),
        )
        .route(
            "/api/collection/unplayed",
            get(|| async {
                Json(CollectionResponse {
                    releases: vec![collection_release(None)],
                    pagination: DiscogsPagination {
                        page: 1,
                        pages: 1,
                        per_page: 50,
                        items: 1,
                    },
                })
            }),
        )
        .route(
            "/api/storage/placement/{id}",
            get(|Path(id): Path<i64>| async move {
                if id == 42 {
                    Json(placement(id)).into_response()
                } else {
                    StatusCode::NO_CONTENT.into_response()
                }
            }),
        )
        .route(
            "/api/storage/layout",
            get(|| async { Json(storage_layout()) }),
        )
        .route(
            "/api/analytics/top",
            get(|| async {
                Json(vec![TopRecordDto {
                    discogs_id: 1_000_001,
                    title: "Miles Davis - Kind of Blue".to_string(),
                    record_title: "Kind of Blue".to_string(),
                    artist: "Miles Davis".to_string(),
                    thumb_url: None,
                    count: 7,
                }])
            }),
        )
        .route(
            "/api/analytics/top-artists",
            get(|Query(query): Query<HashMap<String, String>>| async move {
                // Echo the period so the test sees it was passed on
                let artist = match (query.get("from"), query.get("to")) {
                    (Some(from), Some(to)) => format!("{from}..{to}"),
                    _ => "Miles Davis".to_string(),
                };
                Json(vec![TopArtistDto {
                    artist,
                    count: 9,
                    record_count: 2,
                    thumb_urls: vec!["https://i.discogs.com/kob.jpg".to_string()],
                }])
            }),
        )
        .route(
            "/api/analytics/recent",
            get(|| async {
                Json(vec![ListenEventDto {
                    id: 1,
                    record: Some(tracked_record()),
                    timestamp: "2026-10-19T12:00:00Z".to_string(),
                }])
            }),
        )
        .route(
            "/api/analytics/collection/value",
            get(|| async {
                let eur = |value| CollectionValueData {
                    currency: "EUR".to_string(),
                    value,
                };
                Json(CollectionValueResponse {
                    minimum: eur(100.0),
                    median: eur(250.5),
                    maximum: eur(400.0),
                })
            }),
        )
        .route(
            "/api/scan",
            post(|Json(req): Json<ScanRequest>| async move {
                if req.barcode == "known" {
                    (
                        StatusCode::OK,
                        Json(ScanResultDto {
                            success: true,
                            message: "Listen logged".to_string(),
                            record: Some(tracked_record()),
                            discogs_matches: None,
                        }),
                    )
                } else {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ScanResultDto {
                            success: false,
                            message: "Not in collection".to_string(),
                            record: None,
                            discogs_matches: Some(vec![DiscogsMatchDto {
                                id: 7,
                                title: "John Coltrane - Blue Train".to_string(),
                                year: Some("1957".to_string()),
                                thumb_url: None,
                                cover_image: None,
                                format: Some(vec!["Vinyl".to_string()]),
                                country: Some("US".to_string()),
                            }]),
                        }),
                    )
                }
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    VinylMcpServer::new(VinylApiClient::new(
        base_url,
        Some("test-token".to_string()),
        None,
        None,
    ))
}

#[tokio::test]
async fn test_sync_collection_reports_all_counts() {
    let server = mock_backend().await;
    let output = server
        .sync_collection_impl(&server.client)
        .await
        .expect("sync must succeed");
    assert_eq!(
        output,
        "Sync completed successfully: 3 added, 2 updated, 1 removed (120 records in total)."
    );
}

#[tokio::test]
async fn test_add_to_collection_reports_sync_result() {
    let server = mock_backend().await;
    let output = server
        .add_to_collection_impl(
            &server.client,
            Parameters(AddToCollectionArgs { release_id: 99 }),
        )
        .await
        .expect("add must succeed");
    assert!(output.contains("release 99"), "{output}");
    assert!(output.contains("3 added, 2 updated, 1 removed"), "{output}");
    assert!(output.contains("Shelf placement:"), "{output}");
    assert!(output.contains(r#""unitName":"Kallax-1""#), "{output}");
    assert!(
        output.contains("Disraeli Gears"),
        "moves are reported: {output}"
    );
}

#[tokio::test]
async fn test_get_user_collection_passes_storage_filter_and_reports_slot() {
    let server = mock_backend().await;
    let output = server
        .get_user_collection_impl(
            &server.client,
            Parameters(GetCollectionArgs {
                storage_unit: Some("3".to_string()),
                compartment: Some(2),
                ..GetCollectionArgs::default()
            }),
        )
        .await
        .expect("collection must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    let storage = &json["releases"][0]["storage"];
    assert_eq!(storage["unitName"], "Kallax-1");
    assert_eq!(storage["compartment"], 2);

    let output = server
        .get_user_collection_impl(&server.client, Parameters(GetCollectionArgs::default()))
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert!(json["releases"][0].get("storage").is_none());
}

#[tokio::test]
async fn test_get_record_placement_reports_slot_neighbors_and_moves() {
    let server = mock_backend().await;
    let output = server
        .get_record_placement_impl(
            &server.client,
            Parameters(GetRecordPlacementArgs { discogs_id: 42 }),
        )
        .await
        .expect("placement must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["discogsId"], 42);
    assert_eq!(json["slot"]["unitName"], "Kallax-1");
    assert_eq!(json["slot"]["compartment"], 2);
    assert_eq!(json["neighbors"]["previous"]["title"], "Tago Mago");
    assert_eq!(json["neighbors"]["next"]["artist"], "Cure");
    assert_eq!(json["moves"][0]["to"]["compartment"], 3);

    let output = server
        .get_record_placement_impl(
            &server.client,
            Parameters(GetRecordPlacementArgs { discogs_id: 7 }),
        )
        .await
        .expect("no shelf is not an error");
    assert_eq!(
        output,
        "No shelf is configured for the medium of release 7."
    );
}

#[tokio::test]
async fn test_get_storage_layout_reports_compartments() {
    let server = mock_backend().await;
    let output = server
        .get_storage_layout_impl(&server.client)
        .await
        .expect("layout must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    let media = &json["media"][0];
    assert_eq!(media["media"], "vinyl");
    assert_eq!(media["unplacedCount"], 2);
    let compartment = &media["units"][0]["compartments"][0];
    assert_eq!(compartment["used"], 64);
    assert_eq!(compartment["capacity"], 70);
    assert_eq!(compartment["firstArtist"], "ABBA");
}

#[tokio::test]
async fn test_get_top_records_includes_play_count() {
    let server = mock_backend().await;
    let output = server
        .get_top_records_impl(
            &server.client,
            Parameters(AnalyticsDateRangeArgs::default()),
        )
        .await
        .expect("top records must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json[0]["recordTitle"], "Kind of Blue");
    assert_eq!(json[0]["count"], 7);
}

#[tokio::test]
async fn test_get_top_artists_reports_counts_and_passes_the_period() {
    let server = mock_backend().await;
    let output = server
        .get_top_artists_impl(
            &server.client,
            Parameters(AnalyticsDateRangeArgs::default()),
        )
        .await
        .expect("top artists must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json[0]["artist"], "Miles Davis");
    assert_eq!(json[0]["count"], 9);
    assert_eq!(json[0]["recordCount"], 2);

    let output = server
        .get_top_artists_impl(
            &server.client,
            Parameters(AnalyticsDateRangeArgs {
                from: Some("2026-10-01".to_string()),
                to: Some("2026-10-07".to_string()),
            }),
        )
        .await
        .unwrap();
    assert!(output.contains("2026-10-01..2026-10-07"), "{output}");
}

#[tokio::test]
async fn test_get_recent_listens_includes_record() {
    let server = mock_backend().await;
    let output = server
        .get_recent_listens_impl(
            &server.client,
            Parameters(AnalyticsDateRangeArgs::default()),
        )
        .await
        .expect("recent listens must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json[0]["record"]["discogsId"], 42);
    assert_eq!(json[0]["record"]["artist"], "Miles Davis");
}

#[tokio::test]
async fn test_get_collection_value_includes_currency() {
    let server = mock_backend().await;
    let output = server
        .get_collection_value_impl(&server.client)
        .await
        .expect("collection value must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["median"]["value"], 250.5);
    assert_eq!(json["median"]["currency"], "EUR");
}

#[tokio::test]
async fn test_scan_barcode_returns_recognized_record() {
    let server = mock_backend().await;
    let output = server
        .scan_barcode_impl(
            &server.client,
            Parameters(ScanBarcodeArgs {
                barcode: "known".to_string(),
            }),
        )
        .await
        .expect("scan must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["record"]["title"], "Kind of Blue");
}

#[tokio::test]
async fn test_scan_barcode_returns_discogs_suggestions_for_unknown_barcode() {
    let server = mock_backend().await;
    let output = server
        .scan_barcode_impl(
            &server.client,
            Parameters(ScanBarcodeArgs {
                barcode: "unknown".to_string(),
            }),
        )
        .await
        .expect("scan result with suggestions must be returned, not an error");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["success"], false);
    assert_eq!(json["discogsMatches"][0]["id"], 7);
}

#[tokio::test]
async fn test_search_discogs_passes_structured_filters() {
    let server = mock_backend().await;
    let output = server
        .search_discogs_impl(
            &server.client,
            Parameters(SearchDiscogsArgs {
                catno: Some("SHVL 804".to_string()),
                label: Some("Harvest".to_string()),
                ..SearchDiscogsArgs::default()
            }),
        )
        .await
        .expect("search must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["results"][0]["title"], "catno=SHVL 804&label=Harvest");
    assert_eq!(json["results"][0]["label"][0], "Harvest");
}

#[tokio::test]
async fn test_get_label_inbox_returns_images() {
    let server = mock_backend().await;
    let result = server
        .get_label_inbox_impl(
            &server.client,
            Parameters(GetLabelInboxArgs { limit: Some(2) }),
        )
        .await
        .expect("inbox must succeed");
    let json = serde_json::to_value(&result).unwrap();
    let content = json["content"].as_array().unwrap();

    assert_eq!(
        content.len(),
        5,
        "summary + (caption, image) per photo: {json}"
    );
    let summary = content[0]["text"].as_str().unwrap();
    assert!(
        summary.starts_with("2 of 3 open label photo(s)"),
        "{summary}"
    );
    assert_eq!(content[1]["text"], "Label photo 5:");
    assert_eq!(content[2]["type"], "image");
    assert_eq!(content[2]["mimeType"], "image/jpeg");
    let decoded = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        content[2]["data"].as_str().unwrap(),
    )
    .unwrap();
    // the mock echoes the requested max_edge: the tool must ask for the downscaled variant
    assert_eq!(decoded, b"jpeg-5-edge-1024");
    assert_eq!(content[3]["text"], "Label photo 6:");
}

#[tokio::test]
async fn test_resolve_label_photo_sets_status() {
    let server = mock_backend().await;
    let output = server
        .resolve_label_photo_impl(
            &server.client,
            Parameters(ResolveLabelPhotoArgs {
                id: 5,
                status: "identified".to_string(),
                discogs_id: Some(804),
            }),
        )
        .await
        .expect("resolve must succeed");
    assert_eq!(output, "Label photo 5 marked as identified.");

    let err = server
        .resolve_label_photo_impl(
            &server.client,
            Parameters(ResolveLabelPhotoArgs {
                id: 5,
                status: "done".to_string(),
                discogs_id: None,
            }),
        )
        .await
        .unwrap_err();
    assert!(err.contains("Invalid status 'done'"), "{err}");

    let err = server
        .resolve_label_photo_impl(
            &server.client,
            Parameters(ResolveLabelPhotoArgs {
                id: 404,
                status: "failed".to_string(),
                discogs_id: None,
            }),
        )
        .await
        .unwrap_err();
    assert!(err.starts_with("Backend error 404"), "{err}");
}

#[tokio::test]
async fn test_add_to_want_to_have_surfaces_other_backend_errors() {
    let server = mock_backend().await;
    let err = server
        .add_to_want_to_have_impl(
            &server.client,
            Parameters(AddToWantToHaveArgs { discogs_id: 999 }),
        )
        .await
        .expect_err("backend 400 must surface");
    assert_eq!(
        err,
        "Backend error 400 Bad Request: Discogs token is not configured"
    );
}

#[tokio::test]
async fn test_label_prompts_require_confirmation() {
    let server = mock_backend().await;
    let text = |messages: Vec<rmcp::model::PromptMessage>| {
        serde_json::to_value(&messages).unwrap()[0]["content"]["text"]
            .as_str()
            .unwrap()
            .to_string()
    };

    let identify = text(
        server
            .identify_record_from_label(Parameters(IdentifyRecordPromptArgs {
                action: Some("add".to_string()),
            }))
            .await,
    );
    assert!(identify.contains("`search_discogs` with `catno` and `label`"));
    assert!(identify.contains("Never add or log anything before the user has confirmed"));
    assert!(identify.contains("add the record with `add_to_collection`"));
    assert!(identify.contains("`create_manual_record`"));

    let inbox = text(
        server
            .process_label_inbox(Parameters(ProcessLabelInboxPromptArgs { limit: Some(3) }))
            .await,
    );
    assert!(inbox.contains("Fetch up to 3 open photos with `get_label_inbox`"));
    assert!(inbox.contains("`resolve_label_photo`"));
}

#[tokio::test]
async fn test_create_manual_record_reports_the_negative_id() {
    let server = mock_backend().await;
    let output = server
        .create_manual_record_impl(
            &server.client,
            Parameters(CreateManualRecordArgs {
                artist: "Die Sterne".to_string(),
                title: "Posen".to_string(),
                format: "LP".to_string(),
                barcode: Some("4006381333931".to_string()),
                ..CreateManualRecordArgs::default()
            }),
        )
        .await
        .expect("create must succeed");
    let created: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(created["record"]["discogs_id"], -7);
    assert_eq!(created["record"]["source"], "manual");
    assert_eq!(created["placement"]["slot"]["compartment"], 2);

    let err = server
        .create_manual_record_impl(
            &server.client,
            Parameters(CreateManualRecordArgs {
                artist: "Die Sterne".to_string(),
                format: "LP".to_string(),
                ..CreateManualRecordArgs::default()
            }),
        )
        .await
        .unwrap_err();
    assert!(
        err.contains("400") && err.contains("title is required"),
        "{err}"
    );
}

#[tokio::test]
async fn test_check_manual_record_lists_candidates() {
    let server = mock_backend().await;
    let output = server
        .check_manual_record_impl(&server.client, Parameters(CheckManualRecordArgs { id: -7 }))
        .await
        .expect("check must succeed");
    let candidates: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(candidates[0]["discogsId"], 1001);
    assert_eq!(candidates[0]["matchedBy"], "barcode");
    assert_eq!(candidates[0]["inCollection"], serde_json::json!([555]));

    let none = server
        .check_manual_record_impl(&server.client, Parameters(CheckManualRecordArgs { id: -8 }))
        .await
        .expect("check must succeed");
    assert_eq!(none, "No Discogs release found for manual record -8.");
}

#[tokio::test]
async fn test_take_over_manual_record_passes_mode_and_target() {
    let server = mock_backend().await;
    let args = |mode: Option<TakeoverMode>, target: Option<i64>| {
        Parameters(TakeOverManualRecordArgs {
            id: -7,
            release_id: 1001,
            mode,
            target_instance_id: target,
        })
    };

    let output = server
        .take_over_manual_record_impl(&server.client, args(None, None))
        .await
        .expect("takeover must succeed");
    let result: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(result["mode"], "new_copy");
    assert_eq!(result["instanceId"], 900);
    assert_eq!(result["record"]["discogs_id"], 1001);
    assert_eq!(result["record"]["listen_count"], 2);

    let merged = server
        .take_over_manual_record_impl(&server.client, args(Some(TakeoverMode::Merge), Some(556)))
        .await
        .expect("merge must succeed");
    let merged: serde_json::Value = serde_json::from_str(&merged).unwrap();
    assert_eq!(merged["mode"], "merge");
    assert_eq!(merged["instanceId"], 556);

    let err = server
        .take_over_manual_record_impl(&server.client, args(Some(TakeoverMode::Merge), None))
        .await
        .unwrap_err();
    assert!(err.contains("555, 556"), "{err}");

    // The tool schema lists the modes, so clients cannot send others
    let schema =
        serde_json::to_string(&VinylMcpServer::take_over_manual_record_tool_attr().input_schema)
            .unwrap();
    assert!(
        schema.contains("new_copy") && schema.contains("merge"),
        "{schema}"
    );
    let invalid = serde_json::from_value::<TakeOverManualRecordArgs>(serde_json::json!({
        "id": -7, "release_id": 1001, "mode": "replace"
    }));
    assert!(invalid.is_err());
}

#[tokio::test]
async fn test_get_want_to_have_returns_the_list() {
    let server = mock_backend().await;
    let output = server
        .get_want_to_have_impl(&server.client)
        .await
        .expect("list must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json[0]["id"], 5);
    assert_eq!(json[0]["discogs_id"], 777);
    assert_eq!(json[0]["artist"], "Tangerine Dream");
    assert_eq!(json[0]["created_at"], "2026-11-05T09:00:00+00:00");
}

#[tokio::test]
async fn test_add_to_want_to_have_reports_the_new_entry() {
    let server = mock_backend().await;
    let output = server
        .add_to_want_to_have_impl(
            &server.client,
            Parameters(AddToWantToHaveArgs { discogs_id: 321 }),
        )
        .await
        .expect("add must succeed");
    assert!(output.contains("Phaedra"), "{output}");
    assert!(output.contains("release 321"), "{output}");
    assert!(output.contains("entry id 6"), "{output}");
}

#[tokio::test]
async fn test_add_to_want_to_have_explains_duplicates() {
    let server = mock_backend().await;
    let err = server
        .add_to_want_to_have_impl(
            &server.client,
            Parameters(AddToWantToHaveArgs { discogs_id: 888 }),
        )
        .await
        .expect_err("owned record must be refused");
    assert_eq!(
        err,
        "Not added to Want-to-Have: Record is already in your collection"
    );
}

#[tokio::test]
async fn test_remove_from_want_to_have_succeeds_and_reports_unknown_ids() {
    let server = mock_backend().await;
    let output = server
        .remove_from_want_to_have_impl(
            &server.client,
            Parameters(RemoveFromWantToHaveArgs { id: 5 }),
        )
        .await
        .expect("remove must succeed");
    assert_eq!(output, "Removed entry 5 from the Want-to-Have list.");

    let err = server
        .remove_from_want_to_have_impl(
            &server.client,
            Parameters(RemoveFromWantToHaveArgs { id: 99 }),
        )
        .await
        .expect_err("unknown id must fail");
    assert!(err.contains("404"), "{err}");
}

#[tokio::test]
async fn test_get_want_to_have_sources_returns_versions_and_shop_links() {
    let server = mock_backend().await;
    let output = server
        .get_want_to_have_sources_impl(
            &server.client,
            Parameters(GetWantToHaveSourcesArgs {
                id: 5,
                release_id: None,
            }),
        )
        .await
        .expect("sources must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["master_id"], 55);
    assert_eq!(json["versions"][0]["is_wanted"], true);
    assert_eq!(json["versions"][0]["stats"]["lowest_price"], 18.5);
    assert!(json["versions"][1]["stats"].is_null());
    assert_eq!(json["shop_links"][0]["shop"], "ebay");
}

#[tokio::test]
async fn test_get_want_to_have_sources_with_release_id_returns_that_versions_stats() {
    let server = mock_backend().await;
    let output = server
        .get_want_to_have_sources_impl(
            &server.client,
            Parameters(GetWantToHaveSourcesArgs {
                id: 5,
                release_id: Some(101),
            }),
        )
        .await
        .expect("stats must succeed");
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["release_id"], 101);
    assert_eq!(json["lowest_price"], 24.0);
    assert_eq!(json["num_for_sale"], 2);
}

#[tokio::test]
async fn test_get_want_to_have_sources_reports_unknown_entries() {
    let server = mock_backend().await;
    let err = server
        .get_want_to_have_sources_impl(
            &server.client,
            Parameters(GetWantToHaveSourcesArgs {
                id: 99,
                release_id: None,
            }),
        )
        .await
        .expect_err("unknown entry must fail");
    assert!(err.contains("404"), "{err}");
}

#[tokio::test]
async fn test_get_want_to_have_sources_reports_versions_outside_the_master() {
    let server = mock_backend().await;
    let err = server
        .get_want_to_have_sources_impl(
            &server.client,
            Parameters(GetWantToHaveSourcesArgs {
                id: 5,
                release_id: Some(999),
            }),
        )
        .await
        .expect_err("foreign release must fail");
    assert!(err.contains("404"), "{err}");
    assert!(err.contains("not a version"), "{err}");
}

#[test]
fn test_get_want_to_have_sources_args_make_release_id_optional() {
    let args: GetWantToHaveSourcesArgs =
        serde_json::from_value(serde_json::json!({"id": 5})).expect("release_id is optional");
    assert_eq!(args.release_id, None);
}

#[tokio::test]
async fn test_collection_page_drops_app_only_fields_and_whitespace() {
    let server = mock_backend().await;
    let output = server
        .get_user_collection_impl(&server.client, Parameters(GetCollectionArgs::default()))
        .await
        .expect("collection must succeed");

    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    let release = &json["releases"][0];
    assert!(
        release.get("notes").is_none(),
        "condition notes are dropped: {output}"
    );
    assert!(
        release["basic_information"].get("thumb").is_none(),
        "cover thumbnail URL is dropped: {output}"
    );
    assert!(
        release["basic_information"].get("styles").is_none(),
        "empty arrays are dropped: {output}"
    );
    assert!(
        release["basic_information"]["title"].is_string(),
        "the rest of the release survives"
    );
    assert!(
        !output.contains('\n'),
        "compact JSON has no pretty-printing whitespace"
    );
}

#[tokio::test]
async fn test_unplayed_collection_page_is_trimmed_too() {
    let server = mock_backend().await;
    let output = server
        .get_unplayed_records_impl(
            &server.client,
            Parameters(GetUnplayedRecordsArgs {
                page: None,
                per_page: None,
            }),
        )
        .await
        .expect("unplayed records must succeed");

    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert!(json["releases"][0].get("notes").is_none(), "{output}");
    assert!(!output.contains('\n'), "{output}");
}

/// Login endpoint plus a collection endpoint that only accepts the freshly issued token.
async fn auth_mock_backend(logins: Arc<AtomicUsize>) -> (VinylMcpServer, Arc<AtomicUsize>) {
    let app = Router::new()
        .route(
            "/api/users/login",
            post({
                let logins = logins.clone();
                move || {
                    logins.fetch_add(1, Ordering::SeqCst);
                    async move {
                        Json(serde_json::json!({
                            "id": 1,
                            "username": "opolm",
                            "isAdmin": false,
                            "isActive": true,
                            "token": "fresh-token"
                        }))
                    }
                }
            }),
        )
        .route(
            "/api/collection",
            get(|headers: HeaderMap| async move {
                let authorized = headers
                    .get(axum::http::header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    == Some("Bearer fresh-token");
                if authorized {
                    Json(CollectionResponse {
                        releases: vec![collection_release(None)],
                        pagination: DiscogsPagination {
                            page: 1,
                            pages: 1,
                            per_page: 50,
                            items: 1,
                        },
                    })
                    .into_response()
                } else {
                    (
                        StatusCode::UNAUTHORIZED,
                        Json(serde_json::json!({"detail": "Invalid token"})),
                    )
                        .into_response()
                }
            }),
        )
        .route(
            "/api/collection/unplayed",
            get(|| async {
                Json(CollectionResponse {
                    releases: vec![collection_release(None)],
                    pagination: DiscogsPagination {
                        page: 1,
                        pages: 1,
                        per_page: 50,
                        items: 1,
                    },
                })
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let client = VinylApiClient::new(
        base_url,
        Some("expired-token".to_string()),
        Some("opolm".to_string()),
        Some("secret".to_string()),
    );
    (VinylMcpServer::new(client), logins)
}

#[tokio::test]
async fn test_rejected_token_is_refreshed_and_the_call_retried() {
    let logins = Arc::new(AtomicUsize::new(0));
    let (server, logins) = auth_mock_backend(logins).await;

    let output = server
        .get_user_collection_impl(&server.client, Parameters(GetCollectionArgs::default()))
        .await
        .expect("the retried call must succeed");

    assert!(output.contains("Kind of Blue"), "{output}");
    assert_eq!(
        logins.load(Ordering::SeqCst),
        1,
        "exactly one re-login for one expired token"
    );
}

#[tokio::test]
async fn test_parallel_calls_share_one_login() {
    let logins = Arc::new(AtomicUsize::new(0));
    let (server, logins) = auth_mock_backend(logins).await;

    let (a, b, c) = tokio::join!(
        server.get_user_collection_impl(&server.client, Parameters(GetCollectionArgs::default())),
        server.get_user_collection_impl(&server.client, Parameters(GetCollectionArgs::default())),
        server.get_user_collection_impl(&server.client, Parameters(GetCollectionArgs::default())),
    );

    assert!(
        a.is_ok() && b.is_ok() && c.is_ok(),
        "all calls must succeed"
    );
    assert_eq!(
        logins.load(Ordering::SeqCst),
        1,
        "concurrent 401s must not trigger parallel logins"
    );
}
