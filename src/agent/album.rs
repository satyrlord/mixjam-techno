//! Answers to Album Review requests from the reviews of a shelf.
use super::{Body, Request, ReviewProblem};
use crate::album_review::{self, Energy, Kind, Query, collection};
use std::path::{Path, PathBuf};

fn parse_opt<T>(
    text: &Option<String>,
    f: fn(&str) -> Result<T, String>,
) -> Result<Option<T>, String> {
    text.as_deref().map(f).transpose()
}

fn build_query(
    id: &Option<String>,
    artist: &Option<String>,
    tag: &Option<String>,
    energy: &Option<String>,
    kind: &Option<String>,
    search: &Option<String>,
) -> Result<Query, String> {
    Ok(Query {
        id: id.clone(),
        artist: artist.clone(),
        tag: tag.clone(),
        energy: parse_opt(energy, Energy::parse)?,
        kind: parse_opt(kind, Kind::parse)?,
        search: search.clone(),
    })
}

fn read_review_input(
    review: &Option<serde_json::Value>,
    file: &Option<PathBuf>,
) -> Result<album_review::Review, String> {
    match (review, file) {
        (Some(value), None) => album_review::from_value(value.clone()),
        (None, Some(path)) => album_review::read_file(path),
        (Some(_), Some(_)) => {
            Err("Give the review as review={...} or as file=PATH, not both.".into())
        }
        (None, None) => Err("Give the review as review={...} or as file=PATH.".into()),
    }
}

fn save_review(
    shelf: &mut album_review::Shelf,
    review: &Option<serde_json::Value>,
    file: &Option<PathBuf>,
    added: bool,
) -> Result<Body, String> {
    let review = read_review_input(review, file)?;
    let id = review.id.clone();
    if added {
        shelf.add(review)?;
    } else {
        shelf.update(review)?;
    }
    let path = shelf
        .folder()
        .map(|folder| folder.join(format!("{id}.json")))
        .unwrap_or_default();
    Ok(Body::ReviewSaved { id, path, added })
}

fn list_reviews(
    shelf: &album_review::Shelf,
    query: Query,
    sort: &Option<String>,
    offset: usize,
    limit: Option<usize>,
) -> Result<Body, String> {
    let sort = parse_opt(sort, collection::Sort::parse)?.unwrap_or_default();
    let mut found = shelf.find(&query);
    found.sort_by(|a, b| sort.compare(a, b));
    Ok(Body::Reviews {
        folder: shelf.folder().map(Path::to_path_buf),
        total: found.len(),
        reviews: found
            .into_iter()
            .skip(offset)
            .take(limit.unwrap_or(50))
            .map(album_review::Summary::from)
            .collect(),
        problems: shelf
            .problems()
            .iter()
            .map(|(file, error)| ReviewProblem {
                file: file.clone(),
                error: error.clone(),
            })
            .collect(),
    })
}

fn get_review(shelf: &album_review::Shelf, id: &str) -> Result<Body, String> {
    shelf
        .review(id)
        .map(|review| Body::Review {
            review: Box::new(review.clone()),
        })
        .ok_or_else(|| {
            if shelf.folder().is_none() {
                "There is no reviews folder.".to_string()
            } else {
                format!("No review has the id \"{id}\". Use `reviews` to list them.")
            }
        })
}

/// Answer an Album Review request from the reviews of `shelf`, which
/// `add_review` and `update_review` change. Any other request gives `None`.
pub fn album_reply(
    shelf: &mut album_review::Shelf,
    request: &Request,
) -> Option<Result<Body, String>> {
    Some(match request {
        Request::Reviews {
            search,
            artist,
            tag,
            energy,
            kind,
            sort,
            offset,
            limit,
        } => build_query(&None, artist, tag, energy, kind, search)
            .and_then(|query| list_reviews(shelf, query, sort, *offset, *limit)),
        Request::Review { id } => get_review(shelf, id),
        Request::ReviewTracks {
            id,
            artist,
            tag,
            energy,
            kind,
            offset,
            limit,
        } => build_query(id, artist, tag, energy, kind, &None).map(|query| {
            let found = shelf.tracks(&query);
            Body::ReviewTracks {
                total: found.len(),
                tracks: found
                    .into_iter()
                    .skip(*offset)
                    .take(limit.unwrap_or(50))
                    .collect(),
            }
        }),
        Request::AddReview { review, file } => save_review(shelf, review, file, true),
        Request::UpdateReview { review, file } => save_review(shelf, review, file, false),
        _ => return None,
    })
}
