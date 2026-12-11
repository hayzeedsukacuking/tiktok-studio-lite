use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;

pub const MAX_LIVE_FEED_ITEMS: usize = 300;
const MAX_LIKED_USER_CACHE: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveFeedKind {
    Chat,
    HostChat,
    Gift,
    Follow,
    Share,
    Like,
    Join,
    Subscribe,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LiveFeedFilter {
    #[default]
    All,
    Chat,
    Gifts,
    Activity,
}

impl LiveFeedFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Chat, Self::Gifts, Self::Activity];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Chat => "Chat",
            Self::Gifts => "Gifts",
            Self::Activity => "Activity",
        }
    }

    pub fn matches(self, kind: LiveFeedKind) -> bool {
        match self {
            Self::All => true,
            Self::Chat => matches!(kind, LiveFeedKind::Chat | LiveFeedKind::HostChat),
            Self::Gifts => matches!(kind, LiveFeedKind::Gift),
            Self::Activity => matches!(
                kind,
                LiveFeedKind::Follow
                    | LiveFeedKind::Share
                    | LiveFeedKind::Like
                    | LiveFeedKind::Join
                    | LiveFeedKind::Subscribe
                    | LiveFeedKind::System
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveFeedSettings {
    #[serde(default)]
    pub filter: LiveFeedFilter,
    #[serde(default)]
    pub light_cards: bool,
    #[serde(default = "default_true")]
    pub auto_scroll: bool,
    #[serde(default = "default_true")]
    pub show_chat: bool,
    #[serde(default = "default_true")]
    pub show_gifts: bool,
    #[serde(default = "default_true")]
    pub show_follows_shares: bool,
    #[serde(default = "default_true")]
    pub show_likes: bool,
    #[serde(default = "default_true")]
    pub show_joins: bool,
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
    #[serde(default = "default_true")]
    pub sound_follow: bool,
    #[serde(default = "default_true")]
    pub sound_gift: bool,
    #[serde(default = "default_true")]
    pub sound_share: bool,
    #[serde(default)]
    pub custom_sound_follow: String,
    #[serde(default)]
    pub custom_sound_gift: String,
    #[serde(default)]
    pub custom_sound_share: String,
    #[serde(default)]
    pub popout_transparent: bool,
    #[serde(default = "default_popout_opacity_pct")]
    pub popout_opacity_pct: u8,
    #[serde(default)]
    pub popout_clear_bg: bool,
}

fn default_popout_opacity_pct() -> u8 {
    75
}

impl Default for LiveFeedSettings {
    fn default() -> Self {
        Self {
            filter: LiveFeedFilter::All,
            light_cards: false,
            auto_scroll: true,
            show_chat: true,
            show_gifts: true,
            show_follows_shares: true,
            show_likes: true,
            show_joins: true,
            sound_enabled: true,
            sound_follow: true,
            sound_gift: true,
            sound_share: true,
            custom_sound_follow: String::new(),
            custom_sound_gift: String::new(),
            custom_sound_share: String::new(),
            popout_transparent: false,
            popout_opacity_pct: default_popout_opacity_pct(),
            popout_clear_bg: false,
        }
    }
}

impl LiveFeedSettings {
    pub fn sound_enabled_for(&self, kind: LiveFeedKind) -> bool {
        if !self.sound_enabled {
            return false;
        }
        match kind {
            LiveFeedKind::Follow => self.sound_follow,
            LiveFeedKind::Gift => self.sound_gift,
            LiveFeedKind::Share => self.sound_share,
            _ => false,
        }
    }

    pub fn custom_sound_for(&self, kind: LiveFeedKind) -> &str {
        match kind {
            LiveFeedKind::Follow => self.custom_sound_follow.trim(),
            LiveFeedKind::Gift => self.custom_sound_gift.trim(),
            LiveFeedKind::Share => self.custom_sound_share.trim(),
            _ => "",
        }
    }

    pub fn matches(&self, kind: LiveFeedKind) -> bool {
        if !self.filter.matches(kind) {
            return false;
        }
        match kind {
            LiveFeedKind::Chat | LiveFeedKind::HostChat => self.show_chat,
            LiveFeedKind::Gift => self.show_gifts,
            LiveFeedKind::Follow | LiveFeedKind::Share | LiveFeedKind::Subscribe => {
                self.show_follows_shares
            }
            LiveFeedKind::Like => self.show_likes,
            LiveFeedKind::Join => self.show_joins,
            LiveFeedKind::System => true,
        }
    }

    pub fn is_filtered(&self) -> bool {
        self.filter != LiveFeedFilter::All
            || !self.show_chat
            || !self.show_gifts
            || !self.show_follows_shares
            || !self.show_likes
            || !self.show_joins
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFeedItem {
    pub id: String,
    pub kind: LiveFeedKind,
    pub user_id: String,
    pub username: String,
    pub display_id: String,
    pub text: String,
    pub gift_id: String,
    pub gift_name: String,
    pub group_id: String,
    pub count: u64,
    pub diamonds: u64,
    pub repeat_end: bool,
    pub avatar_url: String,
    pub avatar_fallback_urls: Vec<String>,
    pub is_follower: bool,
    pub badge_level: u32,
    pub fan_tier: String,
}

#[derive(Debug, Clone, Default)]
pub struct LiveFeedState {
    pub items: VecDeque<LiveFeedItem>,
    liked_users: VecDeque<String>,
    pub viewer_count: u64,
    pub total_likes: u64,
    pub total_diamonds: u64,
    pub follow_count: u64,
    pub share_count: u64,
    pub connected: bool,
    pub transport: String,
    pub unread_while_scrolled: usize,
    next_seq: u64,
}

impl LiveFeedState {
    fn gen_id(&mut self, prefix: &str) -> String {
        self.next_seq = self.next_seq.saturating_add(1);
        format!("{prefix}_{}", self.next_seq)
    }
    pub fn reset_for_new_room(&mut self) {
        self.items.clear();
        self.liked_users.clear();
        self.viewer_count = 0;
        self.total_likes = 0;
        self.total_diamonds = 0;
        self.follow_count = 0;
        self.share_count = 0;
        self.connected = false;
        self.transport.clear();
        self.unread_while_scrolled = 0;
    }

    pub fn clear_messages(&mut self) {
        self.items.clear();
        self.liked_users.clear();
        self.unread_while_scrolled = 0;
    }

    fn push_bounded(&mut self, item: LiveFeedItem) {
        if self.items.len() >= MAX_LIVE_FEED_ITEMS {
            self.items.pop_front();
        }
        self.items.push_back(item);
    }

    pub fn push_host_chat(&mut self, nickname: &str, avatar_url: &str, content: &str) {
        let text = content.trim();
        if text.is_empty() {
            return;
        }
        let user = if nickname.trim().is_empty() {
            "Host"
        } else {
            nickname.trim()
        };
        let id = self.gen_id("host_chat");
        self.push_bounded(LiveFeedItem {
            id,
            kind: LiveFeedKind::HostChat,
            user_id: String::new(),
            username: user.to_string(),
            display_id: String::new(),
            text: text.to_string(),
            gift_id: String::new(),
            gift_name: String::new(),
            group_id: String::new(),
            count: 1,
            diamonds: 0,
            repeat_end: true,
            avatar_url: avatar_url.trim().to_string(),
            avatar_fallback_urls: Vec::new(),
            is_follower: false,
            badge_level: 0,
            fan_tier: String::new(),
        });
    }

    pub fn ingest_im_events(&mut self, data: &Value, host_uid: &str) -> usize {
        if let Some(v) = data["viewerCount"].as_u64() {
            self.viewer_count = v;
        }
        if let Some(l) = data["totalLikes"].as_u64()
            && l >= self.total_likes
        {
            self.total_likes = l;
        }
        if let Some(t) = data["transport"].as_str()
            && !t.is_empty()
        {
            self.transport = t.to_string();
            self.connected = true;
        }

        let Some(events) = data["events"].as_array() else {
            return 0;
        };
        let mut added = 0usize;

        for ev in events {
            let kind_str = ev["kind"].as_str().unwrap_or("");
            let msg_id = ev["msgId"].as_str().unwrap_or("").to_string();
            let user_id = ev["userId"].as_str().unwrap_or("").to_string();
            let username = ev["username"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Viewer")
                .trim()
                .to_string();
            let display_id = ev["displayId"].as_str().unwrap_or("").trim().to_string();
            let text = ev["text"].as_str().unwrap_or("").trim().to_string();
            let avatar_url = ev["avatarUrl"].as_str().unwrap_or("").trim().to_string();
            let avatar_fallback_urls: Vec<String> = ev["avatarUrls"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && *s != avatar_url.as_str())
                        .take(3)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let is_follower = ev["isFollower"].as_bool().unwrap_or(false);
            let badge_level = ev["badgeLevel"].as_u64().unwrap_or(0).min(999) as u32;
            let fan_tier = ev["fanTier"].as_str().unwrap_or("").trim().to_string();

            match kind_str {
                "chat" => {
                    if text.is_empty() {
                        continue;
                    }
                    // Host's own replies are already shown optimistically on send
                    if !host_uid.is_empty() && user_id == host_uid {
                        continue;
                    }
                    let id = if msg_id.is_empty() {
                        self.gen_id("chat")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Chat,
                        user_id,
                        username,
                        display_id,
                        text,
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 1,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "gift" => {
                    let gift_id = ev["giftId"].as_str().unwrap_or("").to_string();
                    let gift_name = ev["giftName"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("Gift")
                        .trim()
                        .to_string();
                    let group_id = ev["groupId"].as_str().unwrap_or("").to_string();
                    let count = ev["count"].as_u64().unwrap_or(1).max(1);
                    let diamonds = ev["diamonds"].as_u64().unwrap_or(0);
                    let repeat_end = ev["repeatEnd"].as_bool().unwrap_or(false);
                    let is_combo = ev["isCombo"].as_bool().unwrap_or(false);

                    // Merge live combo streak in-place when same sender + gift + group is still active
                    let merged = if is_combo {
                        self.items
                            .iter_mut()
                            .rev()
                            .take(40)
                            .find(|it| {
                                it.kind == LiveFeedKind::Gift
                                    && !it.repeat_end
                                    && it.user_id == user_id
                                    && it.gift_id == gift_id
                                    && (group_id.is_empty() || it.group_id == group_id)
                            })
                            .map(|existing| {
                                let delta_diamonds = diamonds.saturating_sub(existing.diamonds);
                                self.total_diamonds =
                                    self.total_diamonds.saturating_add(delta_diamonds);
                                existing.count = existing.count.max(count);
                                existing.diamonds = existing.diamonds.max(diamonds);
                                existing.repeat_end = repeat_end;
                                if existing.avatar_url.is_empty() && !avatar_url.is_empty() {
                                    existing.avatar_url = avatar_url.clone();
                                    existing.avatar_fallback_urls = avatar_fallback_urls.clone();
                                }
                            })
                            .is_some()
                    } else {
                        false
                    };

                    if !merged {
                        self.total_diamonds = self.total_diamonds.saturating_add(diamonds);
                        let id = if msg_id.is_empty() {
                            self.gen_id("gift")
                        } else {
                            msg_id
                        };
                        self.push_bounded(LiveFeedItem {
                            id,
                            kind: LiveFeedKind::Gift,
                            user_id,
                            username,
                            display_id,
                            text: format!("sent {gift_name}"),
                            gift_id,
                            gift_name,
                            group_id,
                            count,
                            diamonds,
                            repeat_end: repeat_end || !is_combo,
                            avatar_url,
                            avatar_fallback_urls,
                            is_follower,
                            badge_level,
                            fan_tier,
                        });
                        added += 1;
                    }
                }
                "follow" => {
                    self.follow_count = self.follow_count.saturating_add(1);
                    let id = if msg_id.is_empty() {
                        self.gen_id("follow")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Follow,
                        user_id,
                        username,
                        display_id,
                        text: "followed you".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 1,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower: true,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "share" => {
                    self.share_count = self.share_count.saturating_add(1);
                    let id = if msg_id.is_empty() {
                        self.gen_id("share")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Share,
                        user_id,
                        username,
                        display_id,
                        text: "shared the LIVE".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 1,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "like" => {
                    let count = ev["count"].as_u64().unwrap_or(1).max(1);
                    if let Some(tot) = ev["totalLikes"].as_u64()
                        && tot >= self.total_likes
                    {
                        self.total_likes = tot;
                    }
                    // Match OG 8504.a255e9e0.js: show each liker once per 300-user window
                    let like_key = if !user_id.is_empty() {
                        user_id.clone()
                    } else {
                        username.clone()
                    };
                    if self.liked_users.iter().any(|u| u == &like_key) {
                        continue;
                    }
                    if self.liked_users.len() >= MAX_LIKED_USER_CACHE {
                        self.liked_users.pop_front();
                    }
                    self.liked_users.push_back(like_key);
                    let id = if msg_id.is_empty() {
                        self.gen_id("like")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Like,
                        user_id,
                        username,
                        display_id,
                        text: "liked the LIVE".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "join" => {
                    let count = ev["count"].as_u64().unwrap_or(0);
                    let id = if msg_id.is_empty() {
                        self.gen_id("join")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Join,
                        user_id,
                        username,
                        display_id,
                        text: "joined".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "subscribe" => {
                    let months = ev["count"].as_u64().unwrap_or(1).max(1);
                    let txt = if text.is_empty() {
                        if months > 1 {
                            format!("subscribed ({months} months)")
                        } else {
                            "subscribed".into()
                        }
                    } else {
                        text
                    };
                    let id = if msg_id.is_empty() {
                        self.gen_id("sub")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Subscribe,
                        user_id,
                        username,
                        display_id,
                        text: txt,
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: months,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower: true,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "system" => {
                    if text.is_empty() {
                        continue;
                    }
                    let id = if msg_id.is_empty() {
                        self.gen_id("sys")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::System,
                        user_id: String::new(),
                        username: "TikTok LIVE".into(),
                        display_id: String::new(),
                        text,
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 0,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url: String::new(),
                        avatar_fallback_urls: Vec::new(),
                        is_follower: false,
                        badge_level: 0,
                        fan_tier: String::new(),
                    });
                    added += 1;
                }
                _ => {}
            }
        }
        added
    }

    pub fn populate_demo_preview(&mut self) {
        self.reset_for_new_room();
        self.connected = true;
        self.transport = "ws".into();
        self.viewer_count = 148;
        self.total_likes = 2450;
        let sample = json!({
            "transport": "ws",
            "viewerCount": 148,
            "totalLikes": 2450,
            "events": [
                { "kind": "share", "msgId": "d5", "userId": "14", "username": "Budi", "text": "shared the LIVE", "badgeLevel": 8 },
                { "kind": "subscribe", "msgId": "d7", "userId": "16", "username": "Tia", "count": 3, "text": "subscribed (3 months)", "fanTier": "III", "isFollower": true },
                { "kind": "join", "msgId": "d1", "userId": "11", "username": "Raka", "text": "joined" },
                { "kind": "chat", "msgId": "d3", "userId": "11", "username": "Raka", "text": "Gas mabar Minecraft bang, lancar banget streamnya!", "badgeLevel": 21 },
                { "kind": "follow", "msgId": "d2", "userId": "12", "username": "Dika", "text": "followed the host", "badgeLevel": 21, "fanTier": "IV", "isFollower": true },
                { "kind": "like", "msgId": "d6", "userId": "15", "username": "Sari", "count": 30, "totalLikes": 2480 },
                { "kind": "gift", "msgId": "d4", "userId": "13", "username": "Nadia", "giftId": "5655", "giftName": "Rose", "count": 15, "diamonds": 15, "isCombo": true, "repeatEnd": true, "groupId": "g1", "badgeLevel": 15 }
            ]
        });
        let _ = self.ingest_im_events(&sample, "");
        self.push_host_chat("hayyzeed", "", "Makasih gift & follow-nya guys!");
    }
}

pub fn detect_alert_sound_kind(
    im_data: &Value,
    settings: &LiveFeedSettings,
) -> Option<LiveFeedKind> {
    if !settings.sound_enabled {
        return None;
    }
    let events = im_data.get("events").and_then(Value::as_array)?;
    let mut found_follow = false;
    let mut found_share = false;
    for ev in events {
        match ev.get("kind").and_then(Value::as_str).unwrap_or("") {
            "gift" if settings.sound_enabled_for(LiveFeedKind::Gift) => {
                return Some(LiveFeedKind::Gift);
            }
            "follow" if settings.sound_enabled_for(LiveFeedKind::Follow) => found_follow = true,
            "share" if settings.sound_enabled_for(LiveFeedKind::Share) => found_share = true,
            _ => {}
        }
    }
    if found_follow {
        Some(LiveFeedKind::Follow)
    } else if found_share {
        Some(LiveFeedKind::Share)
    } else {
        None
    }
}

pub fn format_compact_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
