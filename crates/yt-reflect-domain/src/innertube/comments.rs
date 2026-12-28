use serde_json::{Value, json};

use super::{CLIENT_WEB_REMIX, InnertubeClient, InnertubeError};
use crate::catalog::{Comment, CommentsPage};

const MAX_DEPTH: u8 = 2;

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn find_string(value: &Value, key: &str) -> Option<String> {
    match value {
        Value::Object(map) => map
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| map.values().find_map(|inner| find_string(inner, key))),
        Value::Array(items) => items.iter().find_map(|inner| find_string(inner, key)),
        _ => None,
    }
}

fn token_of(renderer: &Value) -> Option<String> {
    renderer
        .pointer("/continuationEndpoint/continuationCommand/token")
        .or_else(|| renderer.pointer("/button/buttonRenderer/command/continuationCommand/token"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn continuation_items(root: &Value) -> Vec<&Value> {
    let endpoints = root["onResponseReceivedEndpoints"].as_array();
    endpoints
        .into_iter()
        .flatten()
        .flat_map(|endpoint| {
            [
                "reloadContinuationItemsCommand",
                "appendContinuationItemsAction",
            ]
            .into_iter()
            .filter_map(move |key| endpoint[key]["continuationItems"].as_array())
            .flatten()
        })
        .collect()
}

fn parse_comment(model: &Value, mutations: &[Value], depth: u8) -> Option<Comment> {
    let model = if model["commentKey"].is_null() && !model["commentViewModel"].is_null() {
        &model["commentViewModel"]
    } else {
        model
    };
    let payload = |key: &str| {
        let key = model[key].as_str()?;
        mutations
            .iter()
            .find(|mutation| mutation["entityKey"] == key)
            .map(|mutation| &mutation["payload"])
    };
    let entity = &payload("commentKey")?["commentEntityPayload"];
    let state = payload("toolbarStateKey").map(|p| &p["engagementToolbarStateEntityPayload"]);
    let surface = payload("toolbarSurfaceKey").map(|p| &p["engagementToolbarSurfaceEntityPayload"]);
    let action = |key: &str| {
        surface
            .and_then(|surface| {
                surface[key]
                    .pointer("/innertubeCommand/performCommentActionEndpoint/action")?
                    .as_str()
            })
            .map(str::to_owned)
    };
    let id = text(&model["commentId"]);
    let author = text(&entity["author"]["displayName"]);
    if id.is_empty() || author.is_empty() {
        return None;
    }
    Some(Comment {
        id,
        author,
        avatar_url: text(&entity["author"]["avatarThumbnailUrl"]),
        published: text(&entity["properties"]["publishedTime"]),
        text: text(&entity["properties"]["content"]["content"]),
        likes: text(&entity["toolbar"]["likeCountNotliked"]).trim().into(),
        likes_when_liked: text(&entity["toolbar"]["likeCountLiked"]).trim().into(),
        replies: text(&entity["toolbar"]["replyCount"]).trim().into(),
        by_creator: entity["author"]["isCreator"].as_bool().unwrap_or(false),
        hearted: state.is_some_and(|s| s["heartState"] == "TOOLBAR_HEART_STATE_HEARTED"),
        liked: state.is_some_and(|s| s["likeState"] == "TOOLBAR_LIKE_STATE_LIKED"),
        depth,
        replies_token: None,
        reply_params: surface.and_then(|s| find_string(&s["replyCommand"], "createReplyParams")),
        like_action: action("likeCommand"),
        unlike_action: action("unlikeCommand"),
    })
}

fn collect(items: &[&Value], mutations: &[Value], depth: u8, page: &mut CommentsPage) {
    for item in items {
        let thread = &item["commentThreadRenderer"];
        if !thread.is_null() {
            let nested = thread["replies"]["commentRepliesRenderer"]["subThreads"]
                .as_array()
                .map_or(&[][..], Vec::as_slice);
            let Some(mut comment) =
                parse_comment(&thread["commentViewModel"], mutations, depth.min(MAX_DEPTH))
            else {
                continue;
            };
            comment.replies_token = nested
                .iter()
                .find_map(|entry| token_of(&entry["continuationItemRenderer"]));
            page.comments.push(comment);
            let inline: Vec<&Value> = nested
                .iter()
                .filter(|entry| entry["continuationItemRenderer"].is_null())
                .collect();
            collect(&inline, mutations, depth + 1, page);
        } else if !item["commentViewModel"].is_null() {
            page.comments.extend(parse_comment(
                &item["commentViewModel"],
                mutations,
                depth.min(MAX_DEPTH),
            ));
        } else if let Some(token) = token_of(&item["continuationItemRenderer"]) {
            page.continuation = Some(token);
        }
    }
}

pub(crate) fn parse_comments_page(root: &Value, depth: u8) -> CommentsPage {
    let mut page = CommentsPage::default();
    let items = continuation_items(root);
    for item in &items {
        let header = &item["commentsHeaderRenderer"];
        if header.is_null() {
            continue;
        }
        page.count = super::parser::runs_text(Some(&header["countText"]));
        page.create_params = find_string(&header["createRenderer"], "createCommentParams");
        let menu = header["sortMenu"]["sortFilterSubMenuRenderer"]["subMenuItems"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let token = |index: usize| {
            let entry = menu.get(index)?;
            find_string(&entry["continuation"], "continuation")
                .or_else(|| find_string(&entry["serviceEndpoint"], "token"))
        };
        page.top_token = token(0);
        page.newest_token = token(1);
    }
    let mutations = root["frameworkUpdates"]["entityBatchUpdate"]["mutations"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    collect(&items, mutations, depth, &mut page);
    page
}

fn comments_token(watch: &Value) -> Option<String> {
    let tabs = watch
        .pointer(
            "/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs",
        )?
        .as_array()?;
    let tab = tabs
        .iter()
        .map(|tab| &tab["tabRenderer"])
        .find(|tab| tab["title"] == "Comments")
        .or_else(|| {
            tabs.iter()
                .map(|tab| &tab["tabRenderer"])
                .find(|tab| !tab["content"]["sectionListRenderer"].is_null())
        })?;
    find_string(&tab["content"], "continuation").or_else(|| find_string(&tab["content"], "token"))
}

impl InnertubeClient {
    pub fn comments(&self, video_id: &str) -> Result<Option<CommentsPage>, InnertubeError> {
        if video_id.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from("empty video_id")));
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "videoId": video_id
        });
        let watch = self.post_json(&CLIENT_WEB_REMIX, "next", &body, None)?;
        match comments_token(&watch) {
            Some(token) => self.comments_continuation(&token, 0).map(Some),
            None => Ok(None),
        }
    }

    pub fn comments_continuation(
        &self,
        token: &str,
        depth: u8,
    ) -> Result<CommentsPage, InnertubeError> {
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "continuation": token
        });
        let page = self.post_json(&CLIENT_WEB_REMIX, "next", &body, None)?;
        Ok(parse_comments_page(&page, depth))
    }

    pub fn post_comment(&self, create_params: &str, text: &str) -> Result<(), InnertubeError> {
        self.write_comment(
            "comment/create_comment",
            json!({ "createCommentParams": create_params, "commentText": text }),
        )
    }

    pub fn reply_to_comment(&self, reply_params: &str, text: &str) -> Result<(), InnertubeError> {
        self.write_comment(
            "comment/create_comment_reply",
            json!({ "createReplyParams": reply_params, "commentText": text }),
        )
    }

    pub fn comment_action(&self, action: &str) -> Result<(), InnertubeError> {
        self.write_comment(
            "comment/perform_comment_action",
            json!({ "actions": [action] }),
        )
    }

    fn write_comment(&self, endpoint: &str, mut body: Value) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        body["context"] = self.build_context(&CLIENT_WEB_REMIX, None);
        let answer = self.post_json_once(&CLIENT_WEB_REMIX, endpoint, &body)?;
        let failed = answer["actions"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(std::iter::once(&answer["actionResult"]))
            .filter_map(|entry| {
                entry["status"]
                    .as_str()
                    .or_else(|| entry.pointer("/actionResult/status")?.as_str())
            })
            .any(|status| status != "STATUS_SUCCEEDED");
        if failed {
            return Err(InnertubeError::Parse(String::from(
                "YouTube did not accept it",
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(key: &str, author: &str, text: &str) -> Value {
        json!({
            "entityKey": key,
            "payload": { "commentEntityPayload": {
                "author": { "displayName": author, "avatarThumbnailUrl": "https://x/a.jpg", "isCreator": author == "@artist" },
                "properties": { "publishedTime": "2 days ago", "content": { "content": text } },
                "toolbar": { "likeCountNotliked": "12", "likeCountLiked": "13", "replyCount": "2" }
            }}
        })
    }

    #[test]
    fn a_page_has_its_order_replies_and_tokens() {
        let root = json!({
            "onResponseReceivedEndpoints": [
                { "reloadContinuationItemsCommand": { "continuationItems": [
                    { "commentsHeaderRenderer": {
                        "countText": { "runs": [{ "text": "1,503" }, { "text": " Comments" }] },
                        "sortMenu": { "sortFilterSubMenuRenderer": { "subMenuItems": [
                            { "serviceEndpoint": { "continuationCommand": { "token": "TOP" } } },
                            { "serviceEndpoint": { "continuationCommand": { "token": "NEW" } } }
                        ]}}
                    }}
                ]}},
                { "reloadContinuationItemsCommand": { "continuationItems": [
                    { "commentThreadRenderer": {
                        "commentViewModel": { "commentViewModel": {
                            "commentId": "c1", "commentKey": "k1", "toolbarStateKey": "s1"
                        }},
                        "replies": { "commentRepliesRenderer": { "subThreads": [
                            { "continuationItemRenderer": { "continuationEndpoint": {
                                "continuationCommand": { "token": "REPLIES" } } } }
                        ]}}
                    }},
                    { "commentThreadRenderer": { "commentViewModel": { "commentViewModel": {
                        "commentId": "c2", "commentKey": "missing" }}}},
                    { "continuationItemRenderer": { "continuationEndpoint": {
                        "continuationCommand": { "token": "MORE" } } } }
                ]}}
            ],
            "frameworkUpdates": { "entityBatchUpdate": { "mutations": [
                entity("k1", "@artist", "Thank you"),
                { "entityKey": "s1", "payload": { "engagementToolbarStateEntityPayload": {
                    "heartState": "TOOLBAR_HEART_STATE_HEARTED", "likeState": "TOOLBAR_LIKE_STATE_INDIFFERENT" }}}
            ]}}
        });
        let page = parse_comments_page(&root, 0);
        assert_eq!(page.count.as_deref(), Some("1,503 Comments"));
        assert_eq!(page.top_token.as_deref(), Some("TOP"));
        assert_eq!(page.newest_token.as_deref(), Some("NEW"));
        assert_eq!(page.continuation.as_deref(), Some("MORE"));
        assert_eq!(page.comments.len(), 1);
        let first = &page.comments[0];
        assert_eq!(first.text, "Thank you");
        assert_eq!(first.replies_token.as_deref(), Some("REPLIES"));
        assert!(first.by_creator && first.hearted && !first.liked);
    }

    #[test]
    fn the_comments_tab_is_found_without_its_english_title() {
        let watch = json!({ "contents": { "singleColumnMusicWatchNextResultsRenderer": {
        "tabbedRenderer": { "watchNextTabbedResultsRenderer": { "tabs": [
            { "tabRenderer": { "title": "Siguiente", "content": { "musicQueueRenderer": {} } } },
            { "tabRenderer": { "title": "Comentarios", "content": { "sectionListRenderer": {
                "continuations": [{ "nextContinuationData": { "continuation": "TOKEN" } }] } } } }
        ]}}}}});
        assert_eq!(comments_token(&watch).as_deref(), Some("TOKEN"));
        assert_eq!(comments_token(&json!({})), None);
    }

    #[test]
    #[ignore = "needs the network"]
    fn live_comments_arrive() {
        let client = InnertubeClient::new().unwrap();
        let page = client.comments("dQw4w9WgXcQ").unwrap().unwrap();
        println!(
            "count={:?} comments={} more={} top={} newest={}",
            page.count,
            page.comments.len(),
            page.continuation.is_some(),
            page.top_token.is_some(),
            page.newest_token.is_some()
        );
        assert!(!page.comments.is_empty());
        let token = page
            .comments
            .iter()
            .find_map(|comment| comment.replies_token.clone())
            .unwrap();
        let replies = client.comments_continuation(&token, 1).unwrap();
        println!("replies={}", replies.comments.len());
        assert!(replies.comments.iter().all(|reply| reply.depth >= 1));
        let more = client
            .comments_continuation(&page.continuation.unwrap(), 0)
            .unwrap();
        println!("second page={}", more.comments.len());
        assert!(!more.comments.is_empty());
    }
}
