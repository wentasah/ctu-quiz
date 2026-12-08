//! The HTTP API the teacher CLI talks to.
//!
//! Every endpoint except [`oidc_info`] requires an OIDC ID token in the
//! `Authorization: Bearer` header; asking questions additionally requires the
//! login to be on the teacher list or the token to carry a teacher role.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::Utc;
use quiz_common::api::{
    AwardPoints, CreateQuestion, DEFAULT_POINTS_LABEL, OidcInfo, PointsAwarded, QuestionInfo,
    Results, RoomClosed, RoomStatus, WhoAmI,
};

use crate::{
    auth::{ApiUser, Identity, Teacher},
    error::ApiFailure,
    live,
    state::{AppState, MAX_QUESTION_SIZE, Question, Store, Toggled},
};

/// `GET /api/v1/oidc` - lets the CLI discover how to log the teacher in, so
/// that it only has to be configured with the server URL.
pub async fn oidc_info(State(state): State<AppState>) -> Json<OidcInfo> {
    let cfg = &state.cfg;
    Json(OidcInfo {
        issuer: cfg.oidc_issuer.as_str().trim_end_matches('/').to_owned(),
        client_id: cfg.cli_client_id().to_owned(),
        redirect_uri: cfg
            .oidc_cli_redirect_uri
            .as_ref()
            .map(|url| url.to_string()),
        scopes: cfg.oidc_scopes.clone(),
    })
}

/// `GET /api/v1/whoami` - who the CLI is logged in as.
pub async fn whoami(State(state): State<AppState>, ApiUser(user): ApiUser) -> Json<WhoAmI> {
    let is_teacher = state.cfg.is_teacher(&user);
    tracing::info!(login = %user.login, roles = ?user.roles, is_teacher, "whoami");
    Json(WhoAmI {
        login: user.login,
        name: user.name,
        is_teacher,
    })
}

/// `POST /api/v1/room/close` - drops the teacher's room and its questions.
///
/// `quiz logout` calls this before it forgets the token: the lecture is over,
/// so the URL and the code students have been using stop working instead of
/// waiting for the next teacher to inherit them.
pub async fn close_room(State(state): State<AppState>, ApiUser(user): ApiUser) -> Json<RoomClosed> {
    let (closed, questions) = state.close_room(&user.login).await;
    if closed {
        tracing::info!(teacher = %user.login, questions, "room closed");
    }
    Json(RoomClosed { closed, questions })
}

/// `POST /api/v1/room/award` - awards a student points by hand, see
/// [`AwardPoints`].
pub async fn award_points(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Json(request): Json<AwardPoints>,
) -> Result<Json<PointsAwarded>, ApiFailure> {
    let login = check_award_name("login", &request.login).map_err(ApiFailure::bad_request)?;
    if !request.points.is_finite() {
        return Err(ApiFailure::bad_request("the points are not a number"));
    }
    let label = match request.label.as_deref() {
        None => DEFAULT_POINTS_LABEL,
        Some(label) => {
            let label = check_award_name("question id", label).map_err(ApiFailure::bad_request)?;
            // It becomes the source name of the manual entry, which the CLI
            // takes for a file name, as it does that of a real question.
            if label.contains(['/', '\\']) || label.trim_matches('.').is_empty() {
                return Err(ApiFailure::bad_request(format!(
                    "the question id {label:?} is not a file name"
                )));
            }
            label
        }
    };
    let (question, name) = state
        .award_points(&teacher.login, login, request.points, label)
        .await
        .ok_or_else(|| ApiFailure::not_found("no room is open; ask a question first"))?;
    tracing::info!(
        teacher = %teacher.login,
        login,
        points = request.points,
        label = %question.source_name,
        "points awarded by hand"
    );
    Ok(Json(PointsAwarded { question, name }))
}

/// `GET /api/v1/room` - the teacher's room and the questions kept in it, for
/// `quiz status`.
pub async fn room_status(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
) -> Json<RoomStatus> {
    let room = state.room_status(&user.login).await;
    tracing::info!(
        teacher = %user.login,
        questions = room.as_ref().map_or(0, |room| room.questions.len()),
        "room status"
    );
    Json(RoomStatus { room })
}

/// `POST /api/v1/questions` - publishes a question read from a Markdown file.
pub async fn create_question(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Json(request): Json<CreateQuestion>,
) -> Result<(StatusCode, Json<QuestionInfo>), ApiFailure> {
    let mut content =
        quiz_common::parse_with_images(&request.markdown, &request.images).map_err(|error| {
            tracing::info!(
                teacher = %teacher.login,
                source = %request.source_name,
                %error,
                "rejected an unparsable question"
            );
            ApiFailure::bad_request(error.to_string())
        })?;

    if let Err(error) = check_size(&content) {
        tracing::info!(
            teacher = %teacher.login,
            source = %request.source_name,
            size = content.size(),
            "rejected a question that is too big"
        );
        return Err(error);
    }

    if request.shuffle {
        quiz_common::question::shuffle_answers(&mut content);
    }

    let id = state
        .add_question(
            source_name(&request.source_name),
            content,
            request.view,
            &teacher.login,
            request.close_after,
        )
        .await?;

    let mut store = state.store.write().await;
    let vanished = || ApiFailure::internal("the question vanished right after it was created");
    if request.start_countdown
        && let Some(at) = store
            .get_mut(&id)
            .ok_or_else(vanished)?
            .start_countdown(Utc::now())
    {
        state.close_at(id.clone(), at);
    }
    let question = store.get(&id).ok_or_else(vanished)?;

    tracing::info!(
        question = %question.id,
        code = %question.code,
        teacher = %teacher.login,
        source = %question.source_name,
        answers = question.content.as_ref().map_or(0, |c| c.answers.len()),
        show_question = question.view.show_question,
        show_answers = question.view.show_answers,
        shuffled = request.shuffle,
        close_after = request.close_after,
        answer_url = %question.answer_url,
        display_url = %question.display_url,
        "question created"
    );

    Ok((StatusCode::CREATED, Json(store.question_info(question))))
}

/// `GET /api/v1/questions/{id}` - state of a question, including how many
/// students have answered so far.
pub async fn question(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Path(id): Path<String>,
) -> Result<Json<QuestionInfo>, ApiFailure> {
    let store = state.store.read().await;
    Ok(Json(store.question_info(owned(&store, &id, &teacher)?)))
}

/// `GET /api/v1/questions/{id}/events` - the same as [`question`], sent
/// again over server-sent events whenever it changes, so that the CLI can
/// show how many students have answered without asking over and over.
pub async fn question_events(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Path(id): Path<String>,
) -> Result<Response, ApiFailure> {
    owned(&*state.store.read().await, &id, &teacher)?;
    Ok(live::question_stream(state, id).into_response())
}

/// `POST /api/v1/questions/{id}/close` - stops accepting answers, which also
/// switches every open browser over to the bar graph.
pub async fn close_question(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Path(id): Path<String>,
) -> Result<Json<QuestionInfo>, ApiFailure> {
    let mut store = state.store.write().await;

    // Check ownership before taking the mutable borrow.
    owned(&store, &id, &teacher)?;
    let question = store
        .get_mut(&id)
        .ok_or_else(|| ApiFailure::not_found("no such question"))?;

    if question.close() {
        tracing::info!(
            question = %id,
            teacher = %teacher.login,
            answers = question.responses.len(),
            counts = ?question.counts(),
            "question closed"
        );
    }

    // The students in the room switch over to the results.
    store.notify_room_of(&id);

    Ok(Json(store.question_info(owned(&store, &id, &teacher)?)))
}

/// `POST /api/v1/questions/{id}/reveal` - marks the correct answers in the
/// results, on the projector and on the students' screens.
///
/// Only a closed question can be revealed, so that nobody learns the correct
/// answer while they can still change theirs.
pub async fn reveal_question(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Path(id): Path<String>,
) -> Result<Json<QuestionInfo>, ApiFailure> {
    let mut store = state.store.write().await;

    owned(&store, &id, &teacher)?;
    let question = store
        .get_mut(&id)
        .ok_or_else(|| ApiFailure::not_found("no such question"))?;

    if question.is_open() {
        return Err(ApiFailure::conflict(
            "the question is still open; close it before revealing the answers",
        ));
    }
    if question.reveal() {
        tracing::info!(question = %id, teacher = %teacher.login, "answers revealed");
    }
    store.notify_room_of(&id);

    Ok(Json(store.question_info(owned(&store, &id, &teacher)?)))
}

/// `POST /api/v1/questions/{id}/toggle-countdown` - pauses the running
/// `--close-after` countdown, or resumes the paused one, as Space does in
/// `quiz ask`. Without a countdown to toggle, nothing changes;
/// `countdown_paused` in the answer tells what the countdown is like now.
pub async fn toggle_countdown(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Path(id): Path<String>,
) -> Result<Json<QuestionInfo>, ApiFailure> {
    let mut store = state.store.write().await;

    owned(&store, &id, &teacher)?;
    let question = store
        .get_mut(&id)
        .ok_or_else(|| ApiFailure::not_found("no such question"))?;

    let toggled = question.toggle_countdown(Utc::now());
    match toggled {
        Toggled::Paused(left_ms) => {
            tracing::info!(question = %id, teacher = %teacher.login, left_ms, "countdown paused");
        }
        Toggled::Resumed(at) => {
            tracing::info!(question = %id, teacher = %teacher.login, closes_at = %at, "countdown resumed");
            state.close_at(id.clone(), at);
        }
        Toggled::Nothing => {}
    }
    // The projector shows whether the countdown runs.
    if toggled != Toggled::Nothing {
        store.notify_room_of(&id);
    }

    Ok(Json(store.question_info(owned(&store, &id, &teacher)?)))
}

/// `GET /api/v1/questions/{id}/results` - the collected answers, which the CLI
/// writes to a CSV file.
pub async fn results(
    State(state): State<AppState>,
    Teacher(teacher): Teacher,
    Path(id): Path<String>,
) -> Result<Json<Results>, ApiFailure> {
    let store = state.store.read().await;
    let question = owned(&store, &id, &teacher)?;

    tracing::info!(
        question = %id,
        teacher = %teacher.login,
        rows = question.responses.len(),
        "results exported"
    );

    Ok(Json(question.results()))
}

/// Looks up a question and checks that it belongs to this teacher.
fn owned<'a>(store: &'a Store, id: &str, teacher: &Identity) -> Result<&'a Question, ApiFailure> {
    let question = store
        .get(id)
        .ok_or_else(|| ApiFailure::not_found("no such question"))?;

    if question.teacher != teacher.login {
        tracing::warn!(
            question = %id,
            login = %teacher.login,
            owner = %question.teacher,
            "refused access to somebody else's question"
        );
        return Err(ApiFailure::forbidden(
            "this question was asked by another teacher",
        ));
    }
    Ok(question)
}

/// Keeps only the file name of what the CLI sent, and keeps it short: it ends
/// up in the log.
fn source_name(name: &str) -> String {
    let name = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .trim()
        .trim_matches('.');
    let name = if name.is_empty() { "question.md" } else { name };
    name.chars().take(100).collect()
}

/// Longest login or question id [`award_points`] accepts, in characters.
const MAX_AWARD_NAME: usize = 100;

/// `value` trimmed, or why [`award_points`] refuses it as `what`: it ends up
/// in the log, the state file and the room CSV, so it has to be short and
/// on one line.
fn check_award_name<'a>(what: &str, value: &'a str) -> Result<&'a str, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(format!("the {what} is empty"));
    }
    if value.chars().count() > MAX_AWARD_NAME {
        return Err(format!(
            "the {what} is longer than {MAX_AWARD_NAME} characters"
        ));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("the {what} contains control characters"));
    }
    Ok(value)
}

/// Refuses a question whose content would take more than
/// [`MAX_QUESTION_SIZE`] of memory.
fn check_size(content: &quiz_common::Question) -> Result<(), ApiFailure> {
    let size = content.size();
    if size > MAX_QUESTION_SIZE {
        return Err(ApiFailure::too_large(format!(
            "the question takes {:.1} MiB with its rendered HTML, at most {} MiB are allowed",
            size as f64 / (1024.0 * 1024.0),
            MAX_QUESTION_SIZE / (1024 * 1024),
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::{http::StatusCode, response::IntoResponse};

    use super::{MAX_AWARD_NAME, MAX_QUESTION_SIZE, check_award_name, check_size, source_name};

    #[test]
    fn award_names_are_short_single_lines() {
        assert_eq!(check_award_name("login", "  novakja1 "), Ok("novakja1"));
        assert!(check_award_name("login", " ").is_err());
        assert!(check_award_name("login", "a\nb").is_err());
        assert!(check_award_name("login", "a\u{1b}[31m").is_err());
        let long = "x".repeat(MAX_AWARD_NAME);
        assert!(check_award_name("login", &long).is_ok());
        assert!(check_award_name("login", &format!("{long}x")).is_err());
    }

    #[test]
    fn a_question_may_take_at_most_the_allowed_size() {
        let mut content = quiz_common::parse_question("Q?\n\n---\n\n- a\n- b\n").unwrap();
        assert!(check_size(&content).is_ok());

        let padding = MAX_QUESTION_SIZE - content.size();
        content.prompt_html.push_str(&" ".repeat(padding));
        assert!(check_size(&content).is_ok());
        content.prompt_html.push(' ');
        let response = check_size(&content).unwrap_err().into_response();
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[test]
    fn source_name_keeps_only_the_file_name() {
        assert_eq!(source_name("labs/01regex/questions.md"), "questions.md");
        assert_eq!(source_name("../../etc/passwd"), "passwd");
        assert_eq!(source_name("  "), "question.md");
        assert_eq!(source_name("question.md"), "question.md");
    }
}
