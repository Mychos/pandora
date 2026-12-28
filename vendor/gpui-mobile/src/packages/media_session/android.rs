use crate::android::jni::{self as jni_helpers, JniExt};
use jni::objects::JValue;

const HELPER_CLASS: &str = "dev.gpui.mobile.GpuiMediaSession";

pub fn init() -> Result<(), String> {
    jni_helpers::with_env(|env| {
        let activity = jni_helpers::activity(env)?;
        let cls = jni_helpers::find_app_class(env, HELPER_CLASS)?;

        env.call_static_method(
            &cls,
            jni::jni_str!("init"),
            jni::jni_sig!("(Landroid/app/Activity;)V"),
            &[JValue::Object(&activity)],
        )
        .map_err(|e| {
            env.exception_describe();
            env.exception_clear();
            e.to_string()
        })?;

        Ok(())
    })
}

pub fn set_metadata(
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
) -> Result<(), String> {
    jni_helpers::with_env(|env| {
        let cls = jni_helpers::find_app_class(env, HELPER_CLASS)?;
        let j_title = env.new_string(title).e()?;
        let j_artist = env.new_string(artist).e()?;
        let j_album = env.new_string(album).e()?;

        env.call_static_method(
            &cls,
            jni::jni_str!("setMetadata"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V"),
            &[
                JValue::Object(&j_title),
                JValue::Object(&j_artist),
                JValue::Object(&j_album),
                JValue::Long(duration_ms as i64),
            ],
        )
        .map_err(|e| {
            env.exception_clear();
            e.to_string()
        })?;

        Ok(())
    })
}

pub fn set_artwork(path: &str) -> Result<(), String> {
    jni_helpers::with_env(|env| {
        let cls = jni_helpers::find_app_class(env, HELPER_CLASS)?;
        let j_path = env.new_string(path).e()?;

        env.call_static_method(
            &cls,
            jni::jni_str!("setArtwork"),
            jni::jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&j_path)],
        )
        .map_err(|e| {
            env.exception_clear();
            e.to_string()
        })?;

        Ok(())
    })
}

pub fn set_playback_state(
    is_playing: bool,
    position_ms: u64,
    speed: f32,
    buffering: bool,
    has_next: bool,
) -> Result<(), String> {
    jni_helpers::with_env(|env| {
        let cls = jni_helpers::find_app_class(env, HELPER_CLASS)?;

        env.call_static_method(
            &cls,
            jni::jni_str!("setPlaybackState"),
            jni::jni_sig!("(ZJFZZ)V"),
            &[
                JValue::Bool(is_playing),
                JValue::Long(position_ms as i64),
                JValue::Float(speed),
                JValue::Bool(buffering),
                JValue::Bool(has_next),
            ],
        )
        .map_err(|e| {
            env.exception_clear();
            e.to_string()
        })?;

        Ok(())
    })
}

pub fn release() -> Result<(), String> {
    jni_helpers::with_env(|env| {
        let cls = jni_helpers::find_app_class(env, HELPER_CLASS)?;

        env.call_static_method(&cls, jni::jni_str!("release"), jni::jni_sig!("()V"), &[])
            .map_err(|e| {
                env.exception_clear();
                e.to_string()
            })?;

        Ok(())
    })
}

/// The word the card shows while a stream is on its way, in the app's language.
pub fn set_loading_label(label: &str) -> Result<(), String> {
    jni_helpers::with_env(|env| {
        let cls = jni_helpers::find_app_class(env, HELPER_CLASS)?;
        let text = env.new_string(label).map_err(|e| e.to_string())?;

        env.call_static_method(
            &cls,
            jni::jni_str!("setLoadingLabel"),
            jni::jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&text)],
        )
        .map_err(|e| {
            env.exception_clear();
            e.to_string()
        })?;

        Ok(())
    })
}
