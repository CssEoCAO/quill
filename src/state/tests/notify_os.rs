//! State reducer tests: OS notification rules (events, alerts, folder counters).
use super::common::*;
use super::*;

const ADA_CHAT: &str = r#"{"@type":"updateNewChat","chat":{"id":7,"title":"Ada","type":{"@type":"chatTypePrivate","user_id":7},"unread_count":0}}"#;
const PINNED: &str = r#"{"@type":"updateNewMessage","message":{"id":60,"chat_id":7,"is_outgoing":false,"content":{"@type":"messagePinMessage","message_id":5}}}"#;
const JOINED: &str = r#"{"@type":"updateNewMessage","message":{"id":61,"chat_id":7,"is_outgoing":false,"content":{"@type":"messageContactRegistered"}}}"#;

#[test]
fn contact_joined_option_gates_the_notification() {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    apply_json(&mut session, &seq, &sink, ADA_CHAT);
    session.app_active = false;
    apply_json(&mut session, &seq, &sink, JOINED);
    assert_eq!(session.settings.pending_notifications.len(), 1);
    session.settings.pending_notifications.clear();
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateOption","name":"disable_contact_registered_notifications","value":{"@type":"optionValueBoolean","value":true}}"#,
    );
    assert!(session.settings.disable_contact_registered_notifications);
    apply_json(&mut session, &seq, &sink, JOINED);
    assert!(session.settings.pending_notifications.is_empty());
}

#[test]
fn pinned_scope_default_gates_the_notification() {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    apply_json(&mut session, &seq, &sink, ADA_CHAT);
    session.app_active = false;
    apply_json(&mut session, &seq, &sink, PINNED);
    assert_eq!(session.settings.pending_notifications.len(), 1);
    session.settings.pending_notifications.clear();
    // The private-chat scope turns pinned-message notifications off.
    session.settings.scope_notification_settings.insert(
        NotificationSettingsScope::PrivateChats,
        ScopeNotificationSettings {
            disable_pinned_message_notifications: true,
            ..ScopeNotificationSettings::default()
        },
    );
    apply_json(&mut session, &seq, &sink, PINNED);
    assert!(session.settings.pending_notifications.is_empty());
    // Ordinary messages still notify.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":62,"chat_id":7,"is_outgoing":false,"content":{"@type":"messageText","text":{"@type":"formattedText","text":"hi","entities":[]}}}}"#,
    );
    assert_eq!(session.settings.pending_notifications.len(), 1);
}

#[test]
fn attention_follows_the_flash_pref_not_the_desktop_switch() {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    apply_json(&mut session, &seq, &sink, ADA_CHAT);
    session.app_active = false;
    session.settings.desktop_notifications = false;
    apply_json(&mut session, &seq, &sink, JOINED);
    assert!(session.settings.pending_notifications.is_empty());
    assert_eq!(session.settings.pending_alerts, [OsAlert::Attention]);
    session.settings.take_alerts();
    session.settings.badge_prefs.flash_bounce = false;
    apply_json(&mut session, &seq, &sink, JOINED);
    assert!(session.settings.pending_alerts.is_empty());
}

#[test]
fn a_focused_open_chat_does_not_ask_for_attention() {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    apply_json(&mut session, &seq, &sink, ADA_CHAT);
    session.app_active = true;
    session.open = crate::state::OpenView::of(Some(ChatId(7)));
    apply_json(&mut session, &seq, &sink, JOINED);
    assert!(session.settings.pending_alerts.is_empty());
}

#[test]
fn folder_chat_counts_feed_the_tab_badge() {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateUnreadChatCount","chat_list":{"@type":"chatListFolder","chat_folder_id":5},"total_count":9,"unread_count":4,"unread_unmuted_count":1,"marked_as_unread_count":0,"marked_as_unread_unmuted_count":0}"#,
    );
    let pair = session.chat_list.folder_unread_chats[&5];
    assert_eq!(
        pair.folder_badge(true),
        Some(FolderBadge {
            count: 4,
            muted: false
        })
    );
    assert_eq!(
        pair.folder_badge(false),
        Some(FolderBadge {
            count: 1,
            muted: false
        })
    );
}

#[test]
fn folder_badge_is_muted_when_only_muted_chats_are_unread() {
    let only_muted = UnreadPair { all: 3, unmuted: 0 };
    assert_eq!(
        only_muted.folder_badge(true),
        Some(FolderBadge {
            count: 3,
            muted: true
        })
    );
    // Excluding muted chats hides the badge entirely.
    assert_eq!(only_muted.folder_badge(false), None);
    assert_eq!(UnreadPair::default().folder_badge(true), None);
}

#[test]
fn unread_mention_in_muted_group_follows_disable_mention_notifications() {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    // Muted group chat inheriting mention-notification defaults from scope.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewChat","chat":{"id":14,"title":"Crew","type":{"@type":"chatTypeSupergroup","supergroup_id":14,"is_channel":false},"unread_count":0,"notification_settings":{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":2147483647,"use_default_sound":true,"sound_id":"0","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":true,"disable_mention_notifications":false}}}"#,
    );
    session.app_active = false;

    // Ordinary message in muted group stays silent.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":40,"chat_id":14,"is_outgoing":false,"content":{"@type":"messageText","text":{"@type":"formattedText","text":"noise","entities":[]}}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());
    assert!(session.settings.pending_alerts.is_empty());

    // Mention in muted group notifies with sound and attention when allowed (default).
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":41,"chat_id":14,"is_outgoing":false,"contains_unread_mention":true,"content":{"@type":"messageText","text":{"@type":"formattedText","text":"@you check this","entities":[]}}}}"#,
    );
    assert_eq!(session.settings.pending_notifications.len(), 1);
    assert_eq!(
        session.settings.pending_notifications[0].sound,
        Some(notify::NotificationSoundKind::Default)
    );
    assert_eq!(session.settings.take_alerts(), [OsAlert::Attention]);
    session.settings.pending_notifications.clear();

    // Disabling mentions on the GroupChats scope suppresses mentions in muted groups.
    session.settings.scope_notification_settings.insert(
        NotificationSettingsScope::GroupChats,
        ScopeNotificationSettings {
            disable_mention_notifications: true,
            ..ScopeNotificationSettings::default()
        },
    );
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":42,"chat_id":14,"is_outgoing":false,"contains_unread_mention":true,"content":{"@type":"messageText","text":{"@type":"formattedText","text":"@you muted","entities":[]}}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());
    assert!(session.settings.pending_alerts.is_empty());

    // A chat-level override re-enabling mentions overrides the scope setting.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateChatNotificationSettings","chat_id":14,"notification_settings":{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":2147483647,"use_default_sound":false,"sound_id":"77","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":false,"disable_mention_notifications":false}}"#,
    );
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":43,"chat_id":14,"is_outgoing":false,"contains_unread_mention":true,"content":{"@type":"messageText","text":{"@type":"formattedText","text":"@you override","entities":[]}}}}"#,
    );
    assert_eq!(session.settings.pending_notifications.len(), 1);
    assert_eq!(
        session.settings.pending_notifications[0].sound,
        Some(notify::NotificationSoundKind::Custom(77))
    );
}

#[test]
fn forum_topic_notification_exceptions_override_parent_chat() {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    // Unmuted forum supergroup.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewChat","chat":{"id":41,"title":"Forum","type":{"@type":"chatTypeSupergroup","supergroup_id":41,"is_channel":false},"unread_count":0,"notification_settings":{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":0,"use_default_sound":true,"sound_id":"0","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":true,"disable_mention_notifications":false}}}"#,
    );
    // Load two topics: topic 2 is explicitly muted; topic 3 inherits default.
    let extra = session.ask_forum_topics(ChatId(41));
    apply_json(
        &mut session,
        &seq,
        &sink,
        &format!(
            r#"{{"@type":"forumTopics","@extra":"{}","total_count":2,"topics":[{{"info":{{"@type":"forumTopicInfo","chat_id":41,"forum_topic_id":2,"name":"Muted","icon":{{"@type":"forumTopicIcon","color":0,"custom_emoji_id":"0"}},"is_general":false,"is_closed":false,"is_hidden":false}},"last_message":null,"order":"2","is_pinned":false,"unread_count":0,"last_read_inbox_message_id":0,"notification_settings":{{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":2147483647,"use_default_sound":true,"sound_id":"0","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":true,"disable_mention_notifications":false}}}},{{"info":{{"@type":"forumTopicInfo","chat_id":41,"forum_topic_id":3,"name":"Loud","icon":{{"@type":"forumTopicIcon","color":0,"custom_emoji_id":"0"}},"is_general":false,"is_closed":false,"is_hidden":false}},"last_message":null,"order":"3","is_pinned":false,"unread_count":0,"last_read_inbox_message_id":0,"notification_settings":{{"@type":"chatNotificationSettings","use_default_mute_for":true,"mute_for":0,"use_default_sound":false,"sound_id":"99","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":true,"disable_mention_notifications":false}}}}],"next_offset_date":0,"next_offset_message_id":0,"next_offset_forum_topic_id":0}}"#,
            extra.0
        ),
    );
    session.app_active = false;

    // Message in muted topic 2 is suppressed even though parent forum is unmuted.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":100,"chat_id":41,"is_outgoing":false,"topic_id":{"@type":"messageTopicForum","forum_topic_id":2},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"quiet","entities":[]}}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());

    // Mention in muted topic 2 still notifies while mentions are allowed.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":101,"chat_id":41,"is_outgoing":false,"contains_unread_mention":true,"topic_id":{"@type":"messageTopicForum","forum_topic_id":2},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"@you here","entities":[]}}}}"#,
    );
    assert_eq!(session.settings.pending_notifications.len(), 1);
    assert_eq!(session.settings.pending_notifications[0].topic_id, Some(2));
    assert_eq!(
        session.settings.pending_notifications[0].sound,
        Some(notify::NotificationSoundKind::Default)
    );
    session.settings.pending_notifications.clear();

    // Disabling mentions on topic 2 itself suppresses mentions there.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateForumTopic","chat_id":41,"forum_topic_id":2,"is_pinned":false,"last_read_inbox_message_id":0,"unread_mention_count":0,"unread_reaction_count":0,"unread_poll_vote_count":0,"notification_settings":{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":2147483647,"use_default_sound":true,"sound_id":"0","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":false,"disable_mention_notifications":true},"draft_message":null}"#,
    );
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":102,"chat_id":41,"is_outgoing":false,"contains_unread_mention":true,"topic_id":{"@type":"messageTopicForum","forum_topic_id":2},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"@you silent","entities":[]}}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());

    // Now mute the parent forum, and explicitly unmute topic 3 (with its custom sound 99).
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateChatNotificationSettings","chat_id":41,"notification_settings":{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":2147483647,"use_default_sound":true,"sound_id":"0","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":true,"disable_mention_notifications":false}}"#,
    );
    // Topic 3 still uses default mute → now inherits the muted forum.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":103,"chat_id":41,"is_outgoing":false,"topic_id":{"@type":"messageTopicForum","forum_topic_id":3},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"inherits mute","entities":[]}}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());

    // Explicitly unmuting topic 3 restores toast and plays topic 3's custom sound 99.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateForumTopic","chat_id":41,"forum_topic_id":3,"is_pinned":false,"last_read_inbox_message_id":0,"unread_mention_count":0,"unread_reaction_count":0,"unread_poll_vote_count":0,"notification_settings":{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":0,"use_default_sound":false,"sound_id":"99","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":false,"disable_pinned_message_notifications":true,"use_default_disable_mention_notifications":true,"disable_mention_notifications":false},"draft_message":null}"#,
    );
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":104,"chat_id":41,"is_outgoing":false,"topic_id":{"@type":"messageTopicForum","forum_topic_id":3},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"unmuted topic","entities":[]}}}}"#,
    );
    assert_eq!(session.settings.pending_notifications.len(), 1);
    assert_eq!(session.settings.pending_notifications[0].topic_id, Some(3));
    assert_eq!(
        session.settings.pending_notifications[0].sound,
        Some(notify::NotificationSoundKind::Custom(99))
    );
    session.settings.pending_notifications.clear();

    // Topic 3 disabled pinned-message notifications, so a pin there does not notify.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":105,"chat_id":41,"is_outgoing":false,"topic_id":{"@type":"messageTopicForum","forum_topic_id":3},"content":{"@type":"messagePinMessage","message_id":104}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());

    // Topic 3 read up to 110 suppresses already-read message 110 even when chat read marker is 0.
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateForumTopic","chat_id":41,"forum_topic_id":3,"is_pinned":false,"last_read_inbox_message_id":110,"unread_mention_count":0,"unread_reaction_count":0,"unread_poll_vote_count":0,"notification_settings":{"@type":"chatNotificationSettings","use_default_mute_for":false,"mute_for":0,"use_default_sound":false,"sound_id":"99","use_default_show_preview":true,"show_preview":true,"use_default_mute_stories":true,"mute_stories":false,"use_default_story_sound":true,"story_sound_id":"0","use_default_show_story_poster":true,"show_story_poster":true,"use_default_disable_pinned_message_notifications":true,"disable_pinned_message_notifications":false,"use_default_disable_mention_notifications":true,"disable_mention_notifications":false},"draft_message":null}"#,
    );
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":110,"chat_id":41,"is_outgoing":false,"topic_id":{"@type":"messageTopicForum","forum_topic_id":3},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"already read","entities":[]}}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());

    // Unknown/unloaded topic falls back cleanly to parent chat mute (currently muted).
    apply_json(
        &mut session,
        &seq,
        &sink,
        r#"{"@type":"updateNewMessage","message":{"id":111,"chat_id":41,"is_outgoing":false,"topic_id":{"@type":"messageTopicForum","forum_topic_id":999},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"unloaded topic","entities":[]}}}}"#,
    );
    assert!(session.settings.pending_notifications.is_empty());
}
